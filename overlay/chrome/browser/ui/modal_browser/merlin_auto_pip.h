// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_AUTO_PIP_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_AUTO_PIP_H_

#include <memory>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/timer.h"

class BrowserWindowInterface;

namespace content {
class WebContents;
}

namespace modal_browser {

inline constexpr char kAutoPipPref[] = "merlin.auto_pip";

// Combines window sight with the tabs occupying its visible panes and sends
// those transitions to Chromium's automatic PiP helper.
class MerlinAutoPip {
 public:
  explicit MerlinAutoPip(BrowserWindowInterface* browser);
  ~MerlinAutoPip();

  void WindowSightChanged(bool visible);
  void TabsChanged();
  void PreferenceChanged();

  // The window is about to hide `contents` for a tab switch. A video playing
  // with sound keeps painting until its floating window shows it, so the
  // video never freezes on the way out.
  void WillHide(content::WebContents* contents);

 private:
  class Hold;

  void Update();
  void ReleaseFinished();

  const raw_ptr<BrowserWindowInterface> browser_;
  bool window_visible_ = false;
  std::vector<base::WeakPtr<content::WebContents>> seen_;
  std::vector<std::unique_ptr<Hold>> holds_;
  base::OneShotTimer tab_change_;
  base::WeakPtrFactory<MerlinAutoPip> weak_factory_{this};
};

// Called by the AppKit window when its visibility changes.
void MerlinAutoPipWindowSightChanged(BrowserWindowInterface* browser,
                                      bool visible);

// Called by the window before a tab switch hides `contents`.
void MerlinAutoPipWillHide(BrowserWindowInterface* browser,
                           content::WebContents* contents);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_AUTO_PIP_H_
