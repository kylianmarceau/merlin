// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_HIDE_MODE_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_HIDE_MODE_H_

#include <string>
#include <string_view>
#include <vector>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "base/values.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/weak_document_ptr.h"

class BrowserWindowInterface;
class Profile;
namespace blink {
class WebMouseEvent;
}
namespace content {
class RenderFrameHost;
class WebContents;
}
namespace gfx {
class PointF;
}

namespace modal_browser {

// Hide anything on a page (`gz`, `:hide`, Hide This). While it is on, letters
// mark the page's blocks and the pointer frames one: a click, Return or a
// letter hides it, on this site from now on, and the mode stays on for the
// next. The page gets no key or click meanwhile. What is hidden is kept by
// merlin_adblock/own_rules.h. One per window; browser UI thread only.
class HideMode : public content::RenderWidgetHostObserver {
 public:
  // `changed` runs when State() does; `say` shows a message.
  HideMode(BrowserWindowInterface* browser,
           base::RepeatingClosure changed,
           base::RepeatingCallback<void(std::string text, bool error)> say);
  HideMode(const HideMode&) = delete;
  HideMode& operator=(const HideMode&) = delete;
  ~HideMode() override;

  // `:hide`'s argument: nothing starts, then bigger, smaller, done, undo.
  void Run(std::string_view verb);
  // Hides the block at a point of the page, in the page view's DIPs.
  void HideAt(const gfx::PointF& point);
  // A key for the page. True when the mode took it. `plain` without Command,
  // Control or Option.
  bool OnKey(std::string_view dom_key, bool plain, bool command);
  // The tab changed, or its document did.
  void PageGone();
  // That part was brought back by itself, so it is no longer Undo's.
  void Forget(std::string_view site, std::string_view selector);

  bool on() const { return on_; }
  // The snapshot's `modal.hide`: {on, last: {serial, label, site, selector}}.
  base::Value State() const;

  // content::RenderWidgetHostObserver:
  void RenderWidgetHostDestroyed(content::RenderWidgetHost* widget) override;

 private:
  struct Hidden {
    std::string site, selector, label;
  };
  void Start();
  void Stop();
  void Undo();
  bool OnMouse(const blink::WebMouseEvent& event);
  // Runs `call` on the page's picker, making one first if `make`.
  void Tell(std::string_view call, bool make = false);
  // A block was chosen. It fades first, then the page's script says which.
  void Await();
  void Ask();
  void Answered(int choice, base::Value answer);
  content::RenderFrameHost* Document() const;

  const raw_ptr<BrowserWindowInterface> browser_;
  base::RepeatingClosure changed_;
  base::RepeatingCallback<void(std::string, bool)> say_;
  bool on_ = false;
  content::WeakDocumentPtr document_;
  content::RenderWidgetHost::MouseEventCallback mouse_;
  base::ScopedObservation<content::RenderWidgetHost,
                          content::RenderWidgetHostObserver>
      widget_{this};
  // The newest last: what Undo brings back.
  std::vector<Hidden> hidden_;
  int serial_ = 0;
  int choice_ = 0;
  base::TimeTicks chosen_;
  base::OneShotTimer ask_;
  base::WeakPtrFactory<HideMode> weak_factory_{this};
};

// For the page's own menu (chrome/browser/renderer_context_menu): the
// command's ID, below the ones Chromium counts down from 57343.
inline constexpr int kHideThisCommand = 57300;
bool CanHideOnPage(content::WebContents* contents);
void HideOnPage(content::WebContents* contents, const gfx::PointF& point);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_HIDE_MODE_H_
