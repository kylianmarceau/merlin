// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_PAGE_ACCESS_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_PAGE_ACCESS_H_

#include <memory>

#include "base/memory/raw_ptr.h"
#include "base/timer/timer.h"
#include "base/values.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_bubble.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_bubble_hide_callback.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_bubble_type.h"

class BrowserWindowInterface;
class ExclusiveAccessBubbleViews;
class ExclusiveAccessBubbleViewsContext;

namespace modal_browser {

// A page that takes over the screen, the pointer or the keyboard is named by
// the shell, over the page (shell/crates/merlin-shell/src/notices.rs), when
// Chromium's bubble would show: as it takes them, and at the first input after
// a quarter of an hour without any. It must never go unsaid, since such a page
// can draw the rest of a browser itself. Should the shell not get to it,
// Chromium's own bubble does.
class PageAccess final : public ExclusiveAccessBubble {
 public:
  // Whether there is anything to say. Full screen of the person's own making
  // keeps the tabs and the toolbar, so nothing can be mistaken for them.
  static bool Says(ExclusiveAccessBubbleType type);

  PageAccess(BrowserWindowInterface* browser,
             ExclusiveAccessBubbleViewsContext* context,
             const ExclusiveAccessBubbleParams& params,
             ExclusiveAccessBubbleHideCallback hidden);
  ~PageAccess() override;

  // The page took something else, or a download started meanwhile.
  void Update(const ExclusiveAccessBubbleParams& params,
              ExclusiveAccessBubbleHideCallback hidden);
  // The page has given everything back.
  void GivenBack();
  // Input in the page. It may have to be said again.
  void OnInput();
  // Whether it is on screen, or about to be.
  bool showing() const;
  // Whether the page still has what was last said.
  bool taken() const { return Says(params_.type); }

 private:
  // ExclusiveAccessBubble:
  void Show() override;
  void Hide() override;

  void Begin(bool takes_screen);
  void SayOtherwise();
  void Answer(ExclusiveAccessBubbleHideReason reason);
  base::Value Described() const;

  const raw_ptr<BrowserWindowInterface> browser_;
  const raw_ptr<ExclusiveAccessBubbleViewsContext> context_;
  // Told once how long it was on screen: a page whose hold of the pointer was
  // read about can take it again without a word.
  ExclusiveAccessBubbleHideCallback hidden_;
  bool shown_ = false;
  // Which time this is (SetShellAccess), and how long the shell has for it.
  int times_ = 0;
  base::OneShotTimer unsaid_;
  // Chromium's own, once the shell has failed to say it.
  std::unique_ptr<ExclusiveAccessBubbleViews> chromium_;
};

}  // namespace modal_browser
#endif
