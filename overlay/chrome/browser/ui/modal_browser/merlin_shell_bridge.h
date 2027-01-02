// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SHELL_BRIDGE_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SHELL_BRIDGE_H_

#include <string>
#include <string_view>
#include "base/functional/callback.h"
#include "base/values.h"
#include "ui/gfx/native_ui_types.h"

class BrowserWindowInterface;
class GURL;
namespace content { class WebContents; }
namespace tabs {
class TabInterface;
}
namespace modal_browser {
// Browser UI thread only. No page renderer can access these functions.
struct ShellPromptReply {
  std::string action;
  std::string text;
  // A sign-in's password, given only with the answer and never kept as a draft.
  std::string secret;
  bool suppress = false;
};
bool ReactShellEnabled();
// Shows the window's newly active page in the place React gave the previous
// one, so a tab switch does not wait for React to re-render. Split views and
// the start page (`start_page`) are left to React.
void RevealActivePage(BrowserWindowInterface* browser, bool start_page);
void NotifyShellWindow(BrowserWindowInterface* browser);
// The same, for something shown on one tab, which may be in the background.
void NotifyShellTab(BrowserWindowInterface* browser, tabs::TabInterface* tab);
// Local modal UI is not part of a tab shared with other windows.
void NotifyShellModal(BrowserWindowInterface* browser);
// A link opened in `browser` by one of the person's rules: `note` is what the
// shell said about it (merlin_link_rules.h).
void SendShellLinkRouted(BrowserWindowInterface* browser, base::DictValue note);
// A modal scroll (j, k, gg, G...) ran in `browser`'s active page: its edge
// colour is read once the scroll has settled.
void ShellPageScrolled(BrowserWindowInterface* browser);
// The addresses the shell draws its start page for (lib/format.ts isStartUrl).
bool IsShellStartUrl(const GURL& url);
// Whether the shell shows its start page for `contents` rather than the page:
// on a start page, and after a search or address typed there until the new
// page has drawn something, so the window never shows an empty page.
bool ShowsShellStartPage(BrowserWindowInterface* browser, content::WebContents* contents);
void SetShellFindState(BrowserWindowInterface* browser, base::DictValue state);
// What the page has taken over: the screen, the pointer or the keyboard
// (`kind`, one of shell::access_kind, `site` and `download`), for the shell to
// say over the page in place of Chromium's bubble, now and again with every
// call; or none once it has given it back. Returns which time this is.
int SetShellAccess(BrowserWindowInterface* browser, base::Value access);
// Whether the shell has put it on screen that time. When it hasn't, the page
// must not go without saying: show Chromium's bubble.
bool ShellSaidAccess(BrowserWindowInterface* browser, int times);
bool ShellFindHasFocus(BrowserWindowInterface* browser);
void SendShellEvent(BrowserWindowInterface* browser, const char* type);
// The link under the pointer in `source`, or an empty `url` once it leaves,
// for the shell to show at the foot of that page in place of Chromium's
// status bubble, which needs a BrowserView (patch 0152). False when Merlin's
// shell doesn't draw the window.
bool ShowShellLinkAddress(BrowserWindowInterface* browser, content::WebContents* source, const GURL& url);
// A two-finger swipe back or forward over `view`'s page, in place of
// Chromium's overlay: how far it has gone (0 to 1, more past its end),
// whether letting go would navigate, and whether it has ended. False when
// the view isn't in a window of the shell, which then draws nothing.
bool ShellHistorySwipe(gfx::NativeView view, bool forward, double progress, bool ready, bool ended);
// Spaces (shell/crates/merlin-state/src/spaces.rs): asks the window's shell to
// change its spaces. `verb` is one of next, prev, go, new, rename, close,
// switch (to `space`), opened (`space` is a saved space, named `arg`, that
// was just opened in the window) or saved (`space` was saved as `arg`). False when `browser` has no React window.
bool SendShellSpaceEvent(BrowserWindowInterface* browser, std::string_view verb, std::string_view arg,
                         std::string_view space);
// Opens a React shell panel: "settings", "history", "bookmarks", "downloads",
// "extensions" or "newTab". False when `browser` has no React window.
bool OpenShellPanel(BrowserWindowInterface* browser, const char* panel);
// With new tabs as a pop-up (Settings > Appearance), shows the shell's
// new-tab pop-up over the current page instead of opening a blank tab.
// False when the setting is off or `browser` has no React window or no tabs;
// the caller then opens a tab as usual.
bool OpenNewTabPopup(BrowserWindowInterface* browser);
// A new tab requested by the shell, without a destination or web opener.
// Only the default blank tab created at process startup is a launch tab.
bool AddShellStartTab(BrowserWindowInterface* browser, bool launch = false);
// True only while the native Start page has no web document to load.
bool IsIdleShellStartTab(content::WebContents* contents);
bool ReopenTabWithUndo(BrowserWindowInterface* browser);
bool PeekShellOptionDownload(BrowserWindowInterface* browser,
                             content::WebContents* source, const GURL& url);
void KeepSharedTabsOnWindowClose(BrowserWindowInterface* browser);
bool HandleShellModifiedLink(BrowserWindowInterface* browser,
                             content::WebContents* source, const GURL& url,
                             bool background);
// Closes the page in a pin so it can be loaded again from the same tile.
// Returns false when the caller should perform its usual tab close.
bool ClosePinnedShellTab(BrowserWindowInterface* browser, int index);
// Ctrl-Tab (forward) or Ctrl-Shift-Tab in a React window: the tab switcher.
// False when `browser` has no React window.
bool CycleShellTabs(BrowserWindowInterface* browser, bool forward);
// Prompt IDs and permitted actions are owned by native code. A reply is consumed
// once; dismissing/closing the owning window replies with an empty action.
std::string ShowShellPrompt(BrowserWindowInterface* browser,
                            base::DictValue prompt,
                            base::OnceCallback<void(ShellPromptReply)> reply);
std::string ShellPromptInput(BrowserWindowInterface* browser, const std::string& id);
// browserctl shell-call, for end-to-end tests only (the caller checks the
// test switch). Runs a bridge method for `browser` through the entry point
// React's calls use and answers `done` with true and the result as JSON, or
// false and an error. A request, answered by a "reply" event, answers when its
// reply arrives, or fails after 30 seconds.
using ShellCallDone = base::OnceCallback<void(bool ok, std::string json_or_error)>;
void RunShellCallForTesting(BrowserWindowInterface* browser, const std::string& method,
                            const std::string& args, ShellCallDone done);
void CancelShellPrompt(BrowserWindowInterface* browser, const std::string& id);
// After Merlin quit unexpectedly: asks whether to restore the last session,
// in place of Chromium's crash bubble, which needs a BrowserView (patch 0079).
// Nothing for a private window.
void ShowShellSessionCrashedPrompt(BrowserWindowInterface* browser);
}  // namespace modal_browser
#endif
