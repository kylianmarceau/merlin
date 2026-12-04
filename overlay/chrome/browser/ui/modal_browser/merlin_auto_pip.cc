// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_auto_pip.h"

#include <algorithm>
#include <tuple>
#include <utility>

#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "chrome/browser/picture_in_picture/auto_picture_in_picture_tab_helper.h"
#include "chrome/browser/picture_in_picture/picture_in_picture_window_manager.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/prefs/pref_service.h"
#include "components/tabs/public/split_tab_data.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "ui/gfx/geometry/size.h"

namespace modal_browser {
namespace {

// How long a page that asked to float keeps painting if its video never
// reaches the floating window (the page declined, or closed the player).
constexpr base::TimeDelta kHoldLimit = base::Seconds(1);

bool UpdatePage(content::WebContents* contents, bool seen, bool enabled) {
  if (auto* helper = AutoPictureInPictureTabHelper::FromWebContents(contents)) {
    return helper->UpdateMerlinPageVisibility(seen, enabled);
  }
  return false;
}

}  // namespace

// Keeps a page that is leaving the screen visible to its renderer, as a
// visible capture does, until its video is in the floating window. Hidden
// first, the page would stop drawing video frames, and the floating window
// would open on a frozen frame until the renderer started drawing again.
class MerlinAutoPip::Hold : public content::WebContentsObserver {
 public:
  Hold(content::WebContents* contents, base::RepeatingClosure done)
      : content::WebContentsObserver(contents),
        capture_(contents->IncrementCapturerCount(gfx::Size(),
                                                  /*stay_hidden=*/false,
                                                  /*stay_awake=*/true,
                                                  /*is_activity=*/false)),
        done_(std::move(done)) {
    limit_.Start(FROM_HERE, kHoldLimit,
                 base::BindOnce(&Hold::Finish, base::Unretained(this)));
  }

  ~Hold() override {
    // Hiding the page notifies its observers; this one is going.
    Observe(nullptr);
  }

  // The floating window shows the video: the page can hide now.
  void MediaPictureInPictureChanged(bool is_picture_in_picture) override {
    if (is_picture_in_picture) {
      Finish();
    }
  }

  void WebContentsDestroyed() override {
    // The capture must end before the page goes.
    std::ignore = capture_.Release();
    Finish();
  }

  bool finished() const { return finished_; }

 private:
  // Ending the hold destroys this object, so do it after the observer call.
  void Finish() {
    if (!finished_) {
      finished_ = true;
      base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(FROM_HERE,
                                                                  done_);
    }
  }

  base::ScopedClosureRunner capture_;
  base::RepeatingClosure done_;
  bool finished_ = false;
  base::OneShotTimer limit_;
};

MerlinAutoPip::MerlinAutoPip(BrowserWindowInterface* browser)
    : browser_(browser) {}
MerlinAutoPip::~MerlinAutoPip() = default;

void MerlinAutoPip::WindowSightChanged(bool visible) {
  window_visible_ = visible;
  TabsChanged();
}

void MerlinAutoPip::TabsChanged() {
  if (browser_->GetType() != BrowserWindowInterface::TYPE_NORMAL) {
    return;
  }
  // Coalesce the tab selection and split edits that form one transition:
  // `:vsplit` activates its new tab, then splits it with the old one, in the
  // same task. Run straight after it, so a video floats as its tab goes.
  tab_change_.Start(FROM_HERE, base::TimeDelta(), this, &MerlinAutoPip::Update);
}

void MerlinAutoPip::PreferenceChanged() {
  // A background tab may still own an automatic player or have one in flight.
  // Update it as well as the panes currently visible.
  auto* strip = browser_->GetTabStripModel();
  if (!browser_->GetProfile()->GetPrefs()->GetBoolean(kAutoPipPref)) {
    for (int i = 0; i < strip->count(); ++i) {
      UpdatePage(strip->GetWebContentsAt(i), false, false);
    }
  }
  TabsChanged();
}

void MerlinAutoPip::WillHide(content::WebContents* contents) {
  if (browser_->GetType() != BrowserWindowInterface::TYPE_NORMAL ||
      !window_visible_ ||
      !browser_->GetProfile()->GetPrefs()->GetBoolean(kAutoPipPref) ||
      contents->IsAudioMuted() || !contents->IsCurrentlyAudible() ||
      !contents->GetCurrentlyPlayingVideoCount() ||
      contents->HasPictureInPictureVideo() ||
      PictureInPictureWindowManager::GetInstance()->GetWebContents() ||
      std::ranges::any_of(holds_, [contents](const auto& hold) {
        return hold->web_contents() == contents;
      })) {
    return;
  }
  holds_.push_back(std::make_unique<Hold>(
      contents, base::BindRepeating(&MerlinAutoPip::ReleaseFinished,
                                    weak_factory_.GetWeakPtr())));
  // Update() decides whether the page floats, once the switch has settled.
  TabsChanged();
}

void MerlinAutoPip::ReleaseFinished() {
  std::erase_if(holds_, [](const auto& hold) {
    return hold->finished() || !hold->web_contents();
  });
}

void MerlinAutoPip::Update() {
  auto* strip = browser_->GetTabStripModel();
  const bool enabled =
      browser_->GetProfile()->GetPrefs()->GetBoolean(kAutoPipPref);
  std::vector<base::WeakPtr<content::WebContents>> seen;
  if (window_visible_ && strip->GetActiveTab()) {
    auto* active = strip->GetActiveTab();
    seen.push_back(active->GetContents()->GetWeakPtr());
    if (auto split = active->GetSplit()) {
      for (auto* tab : strip->GetSplitData(*split)->ListTabs()) {
        if (tab != active) {
          seen.push_back(tab->GetContents()->GetWeakPtr());
        }
      }
    }
  }

  // Close the incoming page's automatic player before the outgoing page
  // tries to open one. Two visible split panes remain visible across focus.
  for (const auto& contents : seen) {
    UpdatePage(contents.get(), true, enabled);
  }
  std::vector<content::WebContents*> declined;
  for (const auto& contents : std::exchange(seen_, seen)) {
    if (contents && strip->GetIndexOfWebContents(contents.get()) >= 0 &&
        !std::ranges::contains(seen_, contents.get(),
                               &base::WeakPtr<content::WebContents>::get) &&
        !UpdatePage(contents.get(), false, enabled)) {
      declined.push_back(contents.get());
    }
  }

  // A held page that is back in view, or that won't float, hides now. One
  // still opening its floating window keeps painting until it shows.
  std::erase_if(holds_, [this, &declined](const auto& hold) {
    auto* contents = hold->web_contents();
    return !contents || std::ranges::contains(declined, contents) ||
           std::ranges::contains(seen_, contents,
                                 &base::WeakPtr<content::WebContents>::get);
  });
}

}  // namespace modal_browser
