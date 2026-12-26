// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
// The peek's page is an ordinary WebContents with this card as its delegate,
// so it gets no tab helpers until it becomes a tab: TabModel attaches them
// when the page is promoted (PromoteMerlinPeek).
#include "chrome/browser/ui/modal_browser/merlin_peek.h"

#import <AppKit/AppKit.h>

#include <cstdint>
#include <map>
#include <memory>
#include <utility>
#include <vector>

#include "base/callback_list.h"
#include "base/functional/bind.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/process/kill.h"
#include "base/scoped_observation.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_window/public/browser_collection_observer.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/global_browser_collection.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_bridge.h"
#include "chrome/browser/ui/tabs/tab_enums.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/input/native_web_keyboard_event.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/keyboard_event_processing_result.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_delegate.h"
#include "content/public/browser/web_contents_observer.h"
#include "third_party/blink/public/common/input/web_input_event.h"
#include "ui/base/base_window.h"
#include "ui/base/page_transition_types.h"
#include "ui/base/window_open_disposition.h"
#include "ui/events/keycodes/keyboard_codes.h"
#include "ui/views/cocoa/native_widget_mac_ns_window_host.h"
#include "url/gurl.h"

namespace modal_browser {

namespace {

class Peek;
// By the tab each belongs to.
using Peeks = std::map<int32_t, std::unique_ptr<Peek>>;
Peeks& AllPeeks() {
  static base::NoDestructor<Peeks> peeks;
  return *peeks;
}
int32_t Key(const tabs::TabInterface* tab) {
  return tab->GetHandle().raw_value();
}

class Peek final : public content::WebContentsDelegate,
                   public content::WebContentsObserver,
                   public BrowserCollectionObserver {
 public:
  Peek(BrowserWindowInterface* browser, tabs::TabInterface* tab)
      : browser_(browser), key_(Key(tab)) {
    browsers_.Observe(GlobalBrowserCollection::GetInstance());
    // The card stays with its tab: hidden while another is in front, gone
    // when the tab closes or leaves for another window.
    tab_changes_.push_back(tab->RegisterDidActivate(base::BindRepeating(
        [](Peek* peek, tabs::TabInterface*) { peek->Wake(); },
        base::Unretained(this))));
    tab_changes_.push_back(tab->RegisterWillDeactivate(base::BindRepeating(
        [](Peek* peek, tabs::TabInterface*) { peek->Hide(); },
        base::Unretained(this))));
    tab_changes_.push_back(tab->RegisterWillDetach(base::BindRepeating(
        [](Peek* peek, tabs::TabInterface*,
           tabs::TabInterface::DetachReason) {
          peek->StopObservingWindow();
          peek->Dismiss();
        },
        base::Unretained(this))));
    // Asleep to save memory, the tab's card sleeps too. A discard keeps the
    // tab's WebContents or replaces it, by feature.
    page_.Watch(tab->GetContents());
    tab_changes_.push_back(tab->RegisterWillDiscardContents(base::BindRepeating(
        [](Peek* peek, tabs::TabInterface*, content::WebContents*,
           content::WebContents* page) {
          peek->Sleep();
          peek->page_.Watch(page);
        },
        base::Unretained(this))));
  }
  Peek(const Peek&) = delete;
  Peek& operator=(const Peek&) = delete;
  ~Peek() override {
    StopObservingWindow();
    Observe(nullptr);
    if (contents_) {
      contents_->SetDelegate(nullptr);
    }
  }

  void Load(const GURL& url) {
    if (closing_ || !browser_) {
      return;
    }
    if (!contents_) {
      content::WebContents::CreateParams create(browser_->GetProfile());
      create.initially_hidden = true;
      contents_ = content::WebContents::Create(create);
      contents_->SetDelegate(this);
      Observe(contents_.get());
    }
    asleep_ = GURL();
    content::NavigationController::LoadURLParams params(url);
    params.transition_type = ui::PAGE_TRANSITION_LINK;
    contents_->GetController().LoadURLWithParams(params);
    NotifyShell();
  }

  // Hides the card now and deletes it once the current call stack, which
  // may be inside the page's delegate, has unwound.
  void Dismiss() {
    if (closing_) {
      return;
    }
    closing_ = true;
    if (contents_) {
      [contents_->GetNativeView().GetNativeNSView() removeFromSuperview];
    }
    // Keys go back to the page the card was over.
    if (Showing()) {
      browser_->GetActiveTabInterface()->GetContents()->Focus();
    }
    NotifyShell();
    DeleteSoon();
  }

  // Takes the page out of the window at once: the next tab is about to show.
  void Hide() {
    if (!closing_ && contents_) {
      [contents_->GetNativeView().GetNativeNSView() removeFromSuperview];
      contents_->WasHidden();
    }
  }
  void Sleep() {
    if (closing_ || !contents_) {
      return;
    }
    asleep_ = contents_->GetVisibleURL();
    Hide();
    Observe(nullptr);
    contents_->SetDelegate(nullptr);
    contents_.reset();
  }
  void Wake() {
    if (!closing_ && asleep_.is_valid()) {
      const GURL url = asleep_;
      Load(url);
    }
  }

  void Promote() {
    if (closing_ || !browser_ || !contents_) {
      return;
    }
    closing_ = true;
    BrowserWindowInterface* browser = browser_;
    StopObservingWindow();
    Observe(nullptr);
    std::unique_ptr<content::WebContents> contents = std::move(contents_);
    contents->SetDelegate(nullptr);
    // The page container React gave the card isn't the tab's; the window
    // places the view when the new tab becomes active.
    NSView* view = contents->GetNativeView().GetNativeNSView();
    [view removeFromSuperview];
    // A tab's page is square (the card rounded it, AttachPage).
    view.layer.cornerRadius = 0;
    view.layer.masksToBounds = NO;
    TabStripModel* strip = browser->GetTabStripModel();
    const int active = strip->active_index();
    strip->InsertWebContentsAt(
        active + 1, std::move(contents),
        AddTabTypes::ADD_ACTIVE | AddTabTypes::ADD_INHERIT_OPENER,
        active >= 0 ? strip->GetTabGroupForTab(active) : std::nullopt);
    NotifyShellWindow(browser);
    DeleteSoon();
  }

  bool closing() const { return closing_; }
  content::WebContents* contents() const {
    return closing_ ? nullptr : contents_.get();
  }

  base::Value State() const {
    if (closing_ || !contents_) {
      return base::Value();
    }
    return base::Value(
        base::DictValue()
            // Which card this is: the window puts its page in on a change.
            .Set("tab", key_)
            .Set("url", contents_->GetVisibleURL().spec())
            .Set("title", base::UTF16ToUTF8(contents_->GetTitle()))
            .Set("loading", contents_->IsLoading())
            .Set("canGoBack", contents_->GetController().CanGoBack()));
  }

  // content::WebContentsDelegate:
  content::WebContents* OpenURLFromTab(
      content::WebContents* source,
      const content::OpenURLParams& params,
      base::OnceCallback<void(content::NavigationHandle&)> callback) override {
    if (params.disposition == WindowOpenDisposition::kCurrentTab) {
      content::NavigationController::LoadURLParams load(params);
      auto handle = source->GetController().LoadURLWithParams(load);
      if (callback && handle) {
        std::move(callback).Run(*handle);
      }
      return source;
    }
    // A link the page opens elsewhere (a modified click, the context menu)
    // opens as the window would open it.
    if (browser_) {
      browser_->OpenGURL(params.url, params.disposition);
    }
    return nullptr;
  }
  content::WebContents* AddNewContents(
      content::WebContents*,
      std::unique_ptr<content::WebContents> new_contents,
      const GURL&,
      WindowOpenDisposition disposition,
      const blink::mojom::WindowFeatures&,
      bool,
      bool*) override {
    // window.open() from the peeked page: a tab in the window.
    if (!browser_) {
      return nullptr;
    }
    content::WebContents* added = new_contents.get();
    browser_->GetTabStripModel()->AppendWebContents(
        std::move(new_contents),
        disposition != WindowOpenDisposition::kNewBackgroundTab);
    return added;
  }
  void CloseContents(content::WebContents*) override { Dismiss(); }
  void NavigationStateChanged(content::WebContents*,
                              content::InvalidateTypes) override {
    NotifyShell();
  }
  void LoadingStateChanged(content::WebContents*, bool) override {
    NotifyShell();
  }
  content::KeyboardEventProcessingResult PreHandleKeyboardEvent(
      content::WebContents*,
      const input::NativeWebKeyboardEvent& event) override {
    if (event.GetType() != blink::WebInputEvent::Type::kRawKeyDown) {
      return content::KeyboardEventProcessingResult::NOT_HANDLED;
    }
    const int modifiers = event.GetModifiers() &
                          (blink::WebInputEvent::kShiftKey |
                           blink::WebInputEvent::kControlKey |
                           blink::WebInputEvent::kAltKey |
                           blink::WebInputEvent::kMetaKey);
    const bool command = modifiers == blink::WebInputEvent::kMetaKey;
    if ((event.windows_key_code == ui::VKEY_ESCAPE && modifiers == 0) ||
        (event.windows_key_code == ui::VKEY_W && command)) {
      Dismiss();
      return content::KeyboardEventProcessingResult::HANDLED;
    }
    if (event.windows_key_code == ui::VKEY_RETURN && command) {
      // After the key event has unwound: promoting takes the page away from
      // this delegate.
      base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
          FROM_HERE,
          base::BindOnce(&Peek::Promote, weak_factory_.GetWeakPtr()));
      return content::KeyboardEventProcessingResult::HANDLED;
    }
    return content::KeyboardEventProcessingResult::NOT_HANDLED;
  }
  bool HandleKeyboardEvent(content::WebContents*,
                           const input::NativeWebKeyboardEvent& event) override {
    // Window shortcuts (Command-T, Command-L) still work in the card.
    if (!browser_ || !browser_->GetWindow() || event.skip_if_unhandled ||
        !event.os_event ||
        event.os_event.Get().type != NSEventTypeKeyDown) {
      return false;
    }
    auto* host = views::NativeWidgetMacNSWindowHost::GetFromNativeWindow(
        browser_->GetWindow()->GetNativeWindow());
    return host && host->RedispatchKeyEvent(event.os_event.Get());
  }

  // content::WebContentsObserver:
  void PrimaryMainFrameRenderProcessGone(base::TerminationStatus) override {
    Dismiss();
  }
  void TitleWasSet(content::NavigationEntry*) override { NotifyShell(); }

  // BrowserCollectionObserver:
  void OnBrowserClosed(BrowserWindowInterface* browser) override {
    if (browser != browser_) {
      return;
    }
    StopObservingWindow();
    Dismiss();
  }

 private:
  // Whether its tab is the one in front.
  bool Showing() const {
    auto* tab = browser_ ? browser_->GetActiveTabInterface() : nullptr;
    return tab && Key(tab) == key_;
  }
  // The card is drawn from the window's state, its mark from its tab's.
  void NotifyShell() {
    if (browser_ && (closing_ || Showing())) {
      NotifyShellTab(browser_, tabs::TabHandle(key_).Get());
    }
  }
  void StopObservingWindow() {
    browser_ = nullptr;
    page_.Watch(nullptr);
    tab_changes_.clear();
    browsers_.Reset();
  }
  void DeleteSoon() {
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(
                       [](int32_t key, base::WeakPtr<Peek> peek) {
                         auto& all = AllPeeks();
                         auto it = all.find(key);
                         if (peek && it != all.end() &&
                             it->second.get() == peek.get()) {
                           all.erase(it);
                         }
                       },
                       key_, weak_factory_.GetWeakPtr()));
  }

  // The page the card is over, which may be put to sleep.
  class Page : public content::WebContentsObserver {
   public:
    explicit Page(Peek* peek) : peek_(peek) {}
    void Watch(content::WebContents* page) { Observe(page); }
    void WasDiscarded() override { peek_->Sleep(); }

   private:
    const raw_ptr<Peek> peek_;
  };

  raw_ptr<BrowserWindowInterface> browser_;
  const int32_t key_;
  Page page_{this};
  // Null while asleep, and until the first Load.
  std::unique_ptr<content::WebContents> contents_;
  GURL asleep_;
  bool closing_ = false;
  std::vector<base::CallbackListSubscription> tab_changes_;
  base::ScopedObservation<GlobalBrowserCollection, BrowserCollectionObserver>
      browsers_{this};
  base::WeakPtrFactory<Peek> weak_factory_{this};
};

Peek* Find(const tabs::TabInterface* tab) {
  if (!tab) {
    return nullptr;
  }
  auto& all = AllPeeks();
  auto it = all.find(Key(tab));
  return it == all.end() || it->second->closing() ? nullptr : it->second.get();
}

// The active tab's.
Peek* Front(BrowserWindowInterface* browser) {
  return browser ? Find(browser->GetActiveTabInterface()) : nullptr;
}

}  // namespace

bool OpenMerlinPeek(BrowserWindowInterface* browser, const GURL& url) {
  if (!browser || !ReactShellEnabled() || !url.is_valid() ||
      browser->GetType() != BrowserWindowInterface::TYPE_NORMAL) {
    return false;
  }
  tabs::TabInterface* tab = browser->GetActiveTabInterface();
  if (!tab) {
    return false;
  }
  Peek* peek = Find(tab);
  if (!peek) {
    // A card still closing from before is replaced.
    auto created = std::make_unique<Peek>(browser, tab);
    peek = created.get();
    AllPeeks()[Key(tab)] = std::move(created);
  }
  peek->Load(url);
  return true;
}

void CloseMerlinPeek(BrowserWindowInterface* browser) {
  if (Peek* peek = Front(browser)) {
    peek->Dismiss();
  }
}

void PromoteMerlinPeek(BrowserWindowInterface* browser) {
  if (Peek* peek = Front(browser)) {
    peek->Promote();
  }
}

content::WebContents* MerlinPeekContents(BrowserWindowInterface* browser) {
  Peek* peek = Front(browser);
  return peek ? peek->contents() : nullptr;
}

base::Value MerlinPeekState(BrowserWindowInterface* browser) {
  Peek* peek = Front(browser);
  return peek ? peek->State() : base::Value();
}

bool TabHasMerlinPeek(const tabs::TabInterface* tab) {
  return Find(tab);
}

}  // namespace modal_browser
