// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_hide_mode.h"

#include <utility>

#include "base/functional/bind.h"
#include "base/strings/strcat.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "chrome/browser/merlin_adblock/own_rules.h"
#include "chrome/browser/merlin_adblock/site_look.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/modal_browser/merlin_hide_script.h"
#include "chrome/browser/ui/modal_browser/modal_browser_controller.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "chrome/common/chrome_isolated_world_ids.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "third_party/blink/public/common/input/web_mouse_event.h"
#include "ui/gfx/geometry/point_f.h"

namespace modal_browser {

namespace {

// Home row first, as for link letters. `u` undoes.
constexpr char kLetters[] = "asdfghjklweriopqtyzxcvbnm";
// The page fades the block for 170 ms before it answers.
constexpr base::TimeDelta kFirstAsk = base::Milliseconds(150);
constexpr base::TimeDelta kAskAgain = base::Milliseconds(30);
constexpr base::TimeDelta kGiveUp = base::Seconds(2);
constexpr size_t kMostUndone = 50;

std::string Point(const gfx::PointF& point, content::RenderFrameHost* frame) {
  // The picker turns device pixels into the page's own, whatever its zoom.
  const float scale =
      frame->GetView() ? frame->GetView()->GetDeviceScaleFactor() : 1.0f;
  return base::StrCat({"...((x, y) => { const v = visualViewport, s = v.scale "
                       "* devicePixelRatio; return [x / s + v.offsetLeft, y / "
                       "s + v.offsetTop]; })(",
                       base::NumberToString(point.x() * scale), ", ",
                       base::NumberToString(point.y() * scale), ")"});
}

}  // namespace

HideMode::HideMode(BrowserWindowInterface* browser,
                   base::RepeatingClosure changed,
                   base::RepeatingCallback<void(std::string, bool)> say)
    : browser_(browser), changed_(std::move(changed)), say_(std::move(say)) {
  mouse_ = base::BindRepeating(&HideMode::OnMouse, base::Unretained(this));
}

HideMode::~HideMode() {
  if (widget_.IsObserving()) {
    widget_.GetSource()->RemoveMouseEventCallback(mouse_);
  }
}

void HideMode::Run(std::string_view verb) {
  if (verb.empty()) {
    if (on_) {
      Stop();
    } else {
      Start();
    }
  } else if (verb == "undo") {
    Undo();
  } else if (!on_) {
    if (verb != "done") {
      say_.Run("Start with :hide", true);
    }
  } else if (verb == "done") {
    Stop();
  } else {
    Tell(verb == "bigger" ? "bigger()" : "smaller()");
  }
}

void HideMode::Start() {
  content::WebContents* contents =
      browser_->GetTabStripModel()->GetActiveWebContents();
  if (!CanHideOnPage(contents)) {
    say_.Run("Only parts of web pages can be hidden", true);
    return;
  }
  content::RenderFrameHost* frame = contents->GetPrimaryMainFrame();
  document_ = frame->GetWeakDocumentPtr();
  widget_.Reset();
  widget_.Observe(frame->GetRenderWidgetHost());
  frame->GetRenderWidgetHost()->AddMouseEventCallback(mouse_);
  on_ = true;
  // Keys come to the page, and none goes to a field in it.
  contents->Focus();
  contents->ClearFocusedElement();
  Tell(base::StrCat({"start('", kLetters, "')"}), /*make=*/true);
  changed_.Run();
}

void HideMode::Stop() {
  if (!on_) {
    return;
  }
  on_ = false;
  if (widget_.IsObserving()) {
    widget_.GetSource()->RemoveMouseEventCallback(mouse_);
    widget_.Reset();
  }
  Tell("stop()");
  changed_.Run();
}

void HideMode::PageGone() {
  ask_.Stop();
  ++choice_;
  Stop();
  document_ = content::WeakDocumentPtr();
}

void HideMode::RenderWidgetHostDestroyed(content::RenderWidgetHost* widget) {
  widget_.Reset();
  Stop();
}

void HideMode::HideAt(const gfx::PointF& point) {
  content::WebContents* contents =
      browser_->GetTabStripModel()->GetActiveWebContents();
  if (!CanHideOnPage(contents)) {
    return;
  }
  document_ = contents->GetPrimaryMainFrame()->GetWeakDocumentPtr();
  Tell(base::StrCat({"at(", Point(point, Document()), ")"}), /*make=*/true);
  Await();
}

bool HideMode::OnKey(std::string_view dom_key, bool plain, bool command) {
  if (!on_) {
    return false;
  }
  if (command && base::EqualsCaseInsensitiveASCII(dom_key, "z") &&
      !hidden_.empty()) {
    Undo();
    return true;
  }
  if (!plain) {
    return false;
  }
  if (dom_key == "Escape") {
    Stop();
  } else if (dom_key == "ArrowUp") {
    Tell("bigger()");
  } else if (dom_key == "ArrowDown") {
    Tell("smaller()");
  } else if (dom_key == "Enter") {
    Tell("marked()");
    Await();
  } else if (base::EqualsCaseInsensitiveASCII(dom_key, "u")) {
    Undo();
  } else if (dom_key.size() == 1 && base::IsAsciiAlpha(dom_key[0])) {
    Tell(base::StrCat({"letter('", base::ToLowerASCII(dom_key), "')"}));
    Await();
  } else if (dom_key == " " || dom_key.starts_with("Page") ||
             dom_key == "Home" || dom_key == "End") {
    // They scroll to the rest of the page.
    return false;
  }
  return true;
}

bool HideMode::OnMouse(const blink::WebMouseEvent& event) {
  using Type = blink::WebInputEvent::Type;
  if (!on_ || (event.GetType() != Type::kMouseDown &&
               event.GetType() != Type::kMouseUp)) {
    return false;
  }
  if (event.GetType() == Type::kMouseDown &&
      event.button == blink::WebPointerProperties::Button::kLeft) {
    if (content::RenderFrameHost* frame = Document()) {
      Tell(base::StrCat({"click(", Point(event.PositionInWidget(), frame),
                         ")"}));
      Await();
    }
  }
  return true;
}

void HideMode::Tell(std::string_view call, bool make) {
  if (content::RenderFrameHost* frame = Document()) {
    frame->ExecuteJavaScriptInIsolatedWorld(
        base::UTF8ToUTF16(base::StrCat(
            {make ? kHideScript : "globalThis.__merlinHide?", ".", call})),
        base::DoNothing(), ISOLATED_WORLD_ID_CHROME_INTERNAL);
  }
}

void HideMode::Await() {
  ++choice_;
  chosen_ = base::TimeTicks::Now();
  ask_.Start(FROM_HERE, kFirstAsk, this, &HideMode::Ask);
}

void HideMode::Ask() {
  content::RenderFrameHost* frame = Document();
  if (!frame || base::TimeTicks::Now() - chosen_ > kGiveUp) {
    return;
  }
  frame->ExecuteJavaScriptInIsolatedWorld(
      u"globalThis.__merlinHide?.choice()",
      base::BindOnce(&HideMode::Answered, weak_factory_.GetWeakPtr(), choice_),
      ISOLATED_WORLD_ID_CHROME_INTERNAL);
}

void HideMode::Answered(int choice, base::Value answer) {
  if (choice != choice_) {
    return;
  }
  if (!answer.is_dict()) {
    ask_.Start(FROM_HERE, kAskAgain, this, &HideMode::Ask);
    return;
  }
  const base::DictValue* value = answer.GetDict().FindDict("value");
  if (!value) {
    return;  // Nothing there, or no such letter.
  }
  content::RenderFrameHost* frame = Document();
  const std::string* selector = value->FindString("selector");
  const std::string* label = value->FindString("label");
  if (!frame || !selector || !label) {
    const std::string* error = value->FindString("error");
    say_.Run(error ? *error : "That part can’t be hidden", true);
    return;
  }
  Hidden hidden{merlin_adblock::HiddenSite(frame->GetLastCommittedURL()),
                *selector, *label};
  // Every open page of the site hides it now, this one too.
  if (!merlin_adblock::AddHidden(browser_->GetProfile()->GetPrefs(),
                                 hidden.site, {hidden.selector, hidden.label})) {
    say_.Run("That part can’t be hidden", true);
    return;
  }
  // Hiding something is a change to how the site looks, so it shows.
  merlin_adblock::TurnOnLook(browser_->GetProfile()->GetPrefs(), hidden.site);
  hidden_.push_back(std::move(hidden));
  if (hidden_.size() > kMostUndone) {
    hidden_.erase(hidden_.begin());
  }
  ++serial_;
  if (on_) {
    Tell("again()");
  }
  changed_.Run();
}

void HideMode::Undo() {
  if (hidden_.empty()) {
    say_.Run("Nothing to bring back", true);
    return;
  }
  const Hidden last = std::move(hidden_.back());
  hidden_.pop_back();
  merlin_adblock::RemoveHidden(browser_->GetProfile()->GetPrefs(), last.site,
                               last.selector);
  if (on_) {
    Tell("again()");
  }
  changed_.Run();
}

void HideMode::Forget(std::string_view site, std::string_view selector) {
  if (!std::erase_if(hidden_, [&](const Hidden& hidden) {
        return hidden.site == site && hidden.selector == selector;
      })) {
    return;
  }
  if (on_) {
    Tell("again()");
  }
  changed_.Run();
}

base::Value HideMode::State() const {
  if (!on_ && hidden_.empty()) {
    return base::Value();
  }
  base::DictValue state;
  state.Set("on", on_);
  if (!hidden_.empty()) {
    state.Set("last", base::DictValue()
                          .Set("serial", serial_)
                          .Set("label", hidden_.back().label)
                          .Set("site", hidden_.back().site)
                          .Set("selector", hidden_.back().selector));
  }
  return base::Value(std::move(state));
}

content::RenderFrameHost* HideMode::Document() const {
  content::RenderFrameHost* frame = document_.AsRenderFrameHostIfValid();
  return frame && frame->IsActive() && frame->IsRenderFrameLive() ? frame
                                                                  : nullptr;
}

bool CanHideOnPage(content::WebContents* contents) {
  return contents && tabs::TabInterface::MaybeGetFromContents(contents) &&
         !merlin_adblock::HiddenSite(contents->GetLastCommittedURL()).empty() &&
         contents->GetPrimaryMainFrame()->IsRenderFrameLive();
}

void HideOnPage(content::WebContents* contents, const gfx::PointF& point) {
  auto* tab = tabs::TabInterface::MaybeGetFromContents(contents);
  auto* controller =
      tab ? ModalBrowserController::From(tab->GetBrowserWindowInterface())
          : nullptr;
  if (controller && tab->IsActivated()) {
    controller->hide_mode().HideAt(point);
  }
}

}  // namespace modal_browser
