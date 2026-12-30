// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_LINK_RULES_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_LINK_RULES_H_

class GURL;
class Profile;
namespace content {
class NavigationThrottleRegistry;
}

namespace modal_browser {

// Where links open: a new tab, a compact window or one of the person's
// spaces, by the rules in Settings › General. The shell keeps the rules and
// alone decides (MerlinShellAPI's route_link); this opens what it says.
// Browser UI thread only.

// Remembers which app sent the links application:openURLs: is given. Only
// callable from there, while its Apple event is the current one.
void NoteExternalLinkSender();

// Opens a link another app sent. False to leave it to Chromium, as a new tab
// of the last window. `profile` is the one Chromium would use.
bool RouteExternalLink(const GURL& url, Profile* profile);

// A link clicked on a page to another site: with "Use these rules inside
// Merlin too" it opens where the rules say, and out of a pinned tab it opens
// in a new one, so the pinned tab keeps its page.
void AddLinkRuleThrottle(content::NavigationThrottleRegistry& registry);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_LINK_RULES_H_
