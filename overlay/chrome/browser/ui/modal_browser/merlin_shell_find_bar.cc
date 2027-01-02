// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_shell_find_bar.h"
#include <algorithm>
#include <optional>
#include "base/memory/raw_ptr.h"
#include "base/scoped_observation.h"
#include "base/strings/utf_string_conversions.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/find_bar/find_bar.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_bridge.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/find_in_page/find_notification_details.h"
#include "components/find_in_page/find_result_observer.h"
#include "components/find_in_page/find_tab_helper.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/range/range.h"

namespace modal_browser {
namespace {
class ReactFindBar final : public FindBar,
                           public find_in_page::FindResultObserver,
                           public content::WebContentsObserver {
 public:
  ReactFindBar(BrowserWindowInterface* browser, views::Widget* widget) : browser_(browser), widget_(widget) {}
  FindBarController* GetFindBarController() const override { return controller_; }
  void SetFindBarController(FindBarController* controller) override { controller_ = controller; }
  void Show(bool, bool focus) override { visible_ = true; if (focus) ++focus_; Follow(); Publish(); }
  void Hide(bool) override { visible_ = false; place_.reset(); told_ = gfx::Rect(); Publish(); }
  void SetFocusAndSelection() override { ++focus_; Publish(); }
  void ClearResults(const find_in_page::FindNotificationDetails&) override { text_.clear(); matches_ = ordinal_ = 0; place_.reset(); told_ = gfx::Rect(); Publish(); }
  void StopAnimation() override {}
  void MoveWindowIfNecessary() override {}
  void SetFindTextAndSelectedRange(const std::u16string& text, const gfx::Range& range) override { text_ = text; range_ = range; Publish(); }
  std::u16string_view GetFindText() const override { return text_; }
  gfx::Range GetSelectedRange() const override { return range_; }
  void UpdateUIForFindResult(const find_in_page::FindNotificationDetails& result, const std::u16string& text) override {
    text_ = text; matches_ = std::max(0, result.number_of_matches()); ordinal_ = std::max(0, result.active_match_ordinal()); Publish();
  }
  void AudibleAlert() override {}
  bool IsFindBarVisible() const override { return visible_; }
  void RestoreSavedFocus() override {
    if (auto* contents = browser_->GetTabStripModel()->GetActiveWebContents()) contents->Focus();
  }
  bool HasGlobalFindPasteboard() const override { return true; }
  void UpdateFindBarForChangedWebContents() override { Follow(); Publish(); }
  bool CanPopulateFromSelectedText() override { return true; }
  const FindBarTesting* GetFindBarTesting() const override { return nullptr; }
  bool HasFocus() const override { return visible_ && ShellFindHasFocus(browser_); }
  void CloseOverlappingBubbles() override {}
  views::Widget* GetHostWidget() override { return widget_; }
  // The shell's find field has no case toggle; the state is kept for callers.
  bool IsMatchCase() const override { return match_case_; }
  void SetMatchCase(bool match_case) override { match_case_ = match_case; }
  // find_in_page::FindResultObserver: FindBarController holds some results
  // back, such as those of a lone match, and where it is comes with them.
  void OnFindResultAvailable(content::WebContents*) override {
    // The page says kUnknown as it sets off for a match, then where that will
    // be once it has stopped (patch 0158). Other news repeats the last one.
    const gfx::Rect rect = Told();
    if (!visible_ || rect == told_) return;
    told_ = rect;
    if (rect == kUnknown) return;
    if (rect.IsEmpty()) return Lose();
    ++hops_;
    place_ = rect;
    Publish();
  }
  void OnFindTabHelperDestroyed(find_in_page::FindTabHelper*) override { results_.Reset(); }
  // content::WebContentsObserver: whoever scrolls takes the match elsewhere.
  void DidGetUserInteraction(const blink::WebInputEvent&) override { Lose(); }
  void PrimaryPageChanged(content::Page&) override { Lose(); }
 private:
  static constexpr gfx::Rect kUnknown{-1, -1, 1, 1};
  // Follows the page that is searched, for where its matches are.
  void Follow() {
    auto* contents = browser_->GetTabStripModel()->GetActiveWebContents();
    if (contents == web_contents()) return;
    results_.Reset();
    place_.reset();
    Observe(contents);
    if (auto* helper = contents ? find_in_page::FindTabHelper::FromWebContents(contents) : nullptr) results_.Observe(helper);
    told_ = Told();
  }
  gfx::Rect Told() const {
    return results_.IsObserving() ? results_.GetSource()->find_result().selection_rect() : gfx::Rect();
  }
  void Lose() {
    if (!place_) return;
    place_.reset();
    Publish();
  }
  void Publish() {
    auto state = base::DictValue().Set("visible", visible_).Set("text", base::UTF16ToUTF8(text_))
        .Set("matches", matches_).Set("ordinal", ordinal_).Set("focus", focus_).Set("hops", hops_);
    if (place_)
      state.Set("place", base::DictValue().Set("x", place_->x()).Set("y", place_->y())
                             .Set("width", place_->width()).Set("height", place_->height()));
    SetShellFindState(browser_, std::move(state));
  }
  raw_ptr<BrowserWindowInterface> browser_;
  raw_ptr<views::Widget> widget_;
  raw_ptr<FindBarController> controller_ = nullptr;
  std::u16string text_;
  gfx::Range range_;
  bool visible_ = false;
  int matches_ = 0;
  int ordinal_ = 0;
  int focus_ = 0;
  bool match_case_ = false;
  // How often the page was sent to a match, and where that is in the page's
  // view; and what the page last said of it, known or not.
  int hops_ = 0;
  std::optional<gfx::Rect> place_;
  gfx::Rect told_;
  base::ScopedObservation<find_in_page::FindTabHelper, find_in_page::FindResultObserver> results_{this};
};
}
std::unique_ptr<FindBar> CreateReactFindBar(BrowserWindowInterface* browser, views::Widget* widget) {
  return std::make_unique<ReactFindBar>(browser, widget);
}
}
