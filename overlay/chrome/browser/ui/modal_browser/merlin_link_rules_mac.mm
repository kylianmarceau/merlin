// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_link_rules.h"

#import <AppKit/AppKit.h>

#include <memory>
#include <optional>
#include <string>
#include <utility>

#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/sys_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "base/values.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/profiles/profile_manager.h"
#include "chrome/browser/ui/browser_tabstrip.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/create_browser_window.h"
#include "chrome/browser/ui/browser_window/public/global_browser_collection.h"
#include "chrome/browser/ui/browser_window/public/profile_browser_collection.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_bridge.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_window.h"
#include "chrome/browser/ui/modal_browser/merlin_space_data.h"
#include "chrome/browser/ui/modal_browser/merlin_space_windows.h"
#include "chrome/browser/ui/modal_browser/merlin_tab_space.h"
#include "chrome/browser/ui/tabs/tab_enums.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/tabs/public/tab_interface.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/navigation_throttle.h"
#include "content/public/browser/navigation_throttle_registry.h"
#include "content/public/browser/page_navigator.h"
#include "content/public/browser/web_contents.h"
#include "net/base/registry_controlled_domains/registry_controlled_domain.h"
#include "ui/base/base_window.h"
#include "ui/base/page_transition_types.h"
#include "ui/gfx/geometry/size.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace modal_browser {

namespace {

// Loading a profile, or launching for the link, can come between the event
// and its links.
constexpr base::TimeDelta kSenderLasts = base::Minutes(1);

struct Sender {
  std::string id;
  std::string name;
  base::TimeTicks when;
};
Sender& LastSender() {
  static base::NoDestructor<Sender> sender;
  return *sender;
}

// The person's own regular window used last, for a space to open in; with
// `profile`, the last one with its sign-ins, private ones too.
BrowserWindowInterface* LastWindow(Profile* profile = nullptr) {
  BrowserWindowInterface* found = nullptr;
  GlobalBrowserCollection::GetInstance()->ForEach(
      [&found, profile](BrowserWindowInterface* browser) {
        if (browser->GetType() == BrowserWindowInterface::TYPE_NORMAL &&
            (profile ? browser->GetProfile() == profile
                     : !browser->GetProfile()->IsOffTheRecord()) &&
            !IsHiddenSpaceWindow(browser)) {
          found = browser;
          return false;
        }
        return true;
      },
      BrowserCollection::Order::kActivation);
  return found;
}

void OpenCompact(Profile* profile, const GURL& url) {
  BrowserWindowCreateParams params(BrowserWindowInterface::TYPE_POPUP, profile,
                                   /*from_user_gesture=*/true);
  params.initial_bounds.set_size(gfx::Size(700, 620));
  if (auto* compact = CreateBrowserWindow(std::move(params))) {
    chrome::AddTabAt(compact, url, -1, /*foreground=*/true);
    compact->GetWindow()->Show();
  }
}

// Says which rule chose, in the window the link opened in.
void SayWhy(BrowserWindowInterface* browser, std::optional<base::Value> note) {
  if (browser && note && note->is_dict()) {
    SendShellLinkRouted(browser, std::move(*note).TakeDict());
  }
}

void OpenTab(BrowserWindowInterface* browser,
             const GURL& url,
             std::optional<base::Value> note) {
  chrome::AddTabAt(browser, url, -1, /*foreground=*/true);
  browser->GetWindow()->Activate();
  SayWhy(browser, std::move(note));
}

// Opens `url` as `answer` says. `from` is a window to open in or beside;
// without one a new window is made. False when that is just a new tab.
bool Open(BrowserWindowInterface* from,
          Profile* profile,
          const GURL& url,
          base::DictValue answer) {
  const std::string* place = answer.FindString("place");
  std::optional<base::Value> note = answer.Extract("note");
  if (!place) {
    return false;
  }
  if (*place == "compact") {
    OpenCompact(profile, url);
    return true;
  }
  const std::string* space = answer.FindString("space");
  const std::string* data = answer.FindString("data");
  if (*place == "space" && space && data) {
    if (!from) {
      from = CreateBrowserWindow(BrowserWindowCreateParams(profile, true));
      if (!from) {
        return false;
      }
      from->GetWindow()->Show();
    }
    OpenInSpace(from, url, *data, *space,
                base::BindOnce(
                    [](std::optional<base::Value> note, GURL url,
                       base::WeakPtr<BrowserWindowInterface> from,
                       BrowserWindowInterface* opened) {
                      if (opened) {
                        SayWhy(opened, std::move(note));
                      } else if (from) {
                        // That space is gone: the link still opens.
                        OpenTab(from.get(), url, std::nullopt);
                      }
                    },
                    std::move(note), url, from->GetWeakPtr()));
    return true;
  }
  if (from && note) {
    OpenTab(from, url, std::move(note));
    return true;
  }
  return false;
}

// The page's link was a new tab's or window's first page: with the page
// opened elsewhere, that tab is empty.
void CloseIfEmpty(content::WebContents* contents) {
  auto* tab = tabs::TabInterface::MaybeGetFromContents(contents);
  auto* browser = tab ? tab->GetBrowserWindowInterface() : nullptr;
  if (!browser || !contents->GetController().IsInitialNavigation()) {
    return;
  }
  TabStripModel* strip = browser->GetTabStripModel();
  const int index = strip->GetIndexOfTab(tab);
  if (index != TabStripModel::kNoTab) {
    strip->CloseWebContentsAt(index, TabCloseTypes::CLOSE_NONE);
  }
}

// The person's setting, "on" or "off"; empty while it is the default.
bool SettingIs(NSString* key, NSString* value) {
  return [[NSUserDefaults.standardUserDefaults stringForKey:key]
      isEqualToString:value];
}

bool LeavesSite(content::NavigationHandle& handle) {
  const auto& initiator = handle.GetInitiatorOrigin();
  return initiator && !net::registry_controlled_domains::SameDomainOrHost(
                          handle.GetURL(), *initiator,
                          net::registry_controlled_domains::
                              INCLUDE_PRIVATE_REGISTRIES);
}

// Links out of a pinned tab open beside it, unless the person turned that off.
bool KeepsPage(content::WebContents* contents) {
  auto* tab = tabs::TabInterface::MaybeGetFromContents(contents);
  return tab && tab->IsPinned() &&
         !SettingIs(@"MerlinShell.pinnedTabsStay", @"off");
}

class LinkRule final : public content::NavigationThrottle {
 public:
  explicit LinkRule(content::NavigationThrottleRegistry& registry)
      : NavigationThrottle(registry) {}
  const char* GetNameForLogging() override { return "MerlinLinkRule"; }
  ThrottleCheckResult WillStartRequest() override { return Route(false); }
  // A site may send its links through a page of its own first. The rules are
  // for the link itself; a pinned tab keeps its page all the same.
  ThrottleCheckResult WillRedirectRequest() override {
    return KeepsPage(navigation_handle()->GetWebContents()) ? Route(true)
                                                            : PROCEED;
  }

 private:
  ThrottleCheckResult Route(bool redirected) {
    content::NavigationHandle* handle = navigation_handle();
    content::WebContents* contents = handle->GetWebContents();
    auto* tab = tabs::TabInterface::MaybeGetFromContents(contents);
    auto* browser = tab ? tab->GetBrowserWindowInterface() : nullptr;
    if (!browser ||
        browser->GetType() != BrowserWindowInterface::TYPE_NORMAL ||
        !LeavesSite(*handle)) {
      return PROCEED;
    }
    const GURL url = handle->GetURL();
    auto question = base::DictValue()
                        .Set("url", url.spec())
                        .Set("inside", true)
                        .Set("space", GetTabSpace(contents));
    // The rules leave private windows alone, but a pinned tab keeps its page
    // there too.
    question.Set("redirected",
                 redirected || contents->GetBrowserContext()->IsOffTheRecord());
    if (KeepsPage(contents)) {
      question.Set("tab", base::NumberToString(tab->GetHandle().raw_value()));
      question.Set("page", contents->GetLastCommittedURL().spec());
    }
    base::DictValue answer = RouteShellLink(question);
    const std::string* place = answer.FindString("place");
    if (!place || (*place == "tab" &&
                   contents->GetController().IsInitialNavigation())) {
      return PROCEED;
    }
    if (*place == "beside") {
      // The same request, from the same page, in a tab of its own.
      auto params = content::OpenURLParams::FromNavigationHandle(handle);
      params.disposition = WindowOpenDisposition::kNewForegroundTab;
      params.frame_tree_node_id = content::FrameTreeNodeId();
      base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
          FROM_HERE,
          base::BindOnce(
              [](base::WeakPtr<content::WebContents> contents,
                 content::OpenURLParams params) {
                if (contents) {
                  contents->OpenURL(params, /*navigation_handle_callback=*/{});
                }
              },
              contents->GetWeakPtr(), std::move(params)));
      return CANCEL_AND_IGNORE;
    }
    // Not while the navigation is starting: opening changes the tab list.
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE,
        base::BindOnce(
            [](base::WeakPtr<BrowserWindowInterface> browser,
               base::WeakPtr<content::WebContents> contents, GURL url,
               base::DictValue answer) {
              if (!browser) {
                return;
              }
              Open(browser.get(), browser->GetProfile(), url,
                   std::move(answer));
              if (contents) {
                CloseIfEmpty(contents.get());
              }
            },
            browser->GetWeakPtr(), contents->GetWeakPtr(), url,
            std::move(answer)));
    return CANCEL_AND_IGNORE;
  }
};

}  // namespace

Profile* CompactProfile(BrowserWindowInterface* beside) {
  if (!beside || beside->GetProfile()->IsOffTheRecord()) {
    beside = LastWindow();
  }
  return beside ? beside->GetProfile()
                : ProfileManager::GetLastUsedProfileAllowedByPolicy();
}

void OpenCompactWindow(BrowserWindowInterface* beside, const GURL& url) {
  if (Profile* profile = CompactProfile(beside)) {
    OpenCompact(profile, url);
    [NSApp activateIgnoringOtherApps:YES];
  }
}

bool OpenCompactAsTab(BrowserWindowInterface* compact) {
  TabStripModel* from = compact->GetTabStripModel();
  if (compact->GetType() != BrowserWindowInterface::TYPE_POPUP ||
      from->empty()) {
    return false;
  }
  BrowserWindowInterface* to = LastWindow(compact->GetProfile());
  if (!to) {
    // Made before the page leaves its window, which may be the last one.
    to = CreateBrowserWindow(BrowserWindowCreateParams(
        BrowserWindowInterface::TYPE_NORMAL, compact->GetProfile(),
        /*from_user_gesture=*/true));
  }
  if (!to) {
    return false;
  }
  to->GetTabStripModel()->AppendWebContents(
      from->DetachWebContentsAtForInsertion(from->active_index()),
      /*foreground=*/true);
  to->GetWindow()->Show();
  to->GetWindow()->Activate();
  return true;
}

void NoteExternalLinkSender() {
  Sender sender;
  NSAppleEventDescriptor* event =
      NSAppleEventManager.sharedAppleEventManager.currentAppleEvent;
  const pid_t pid =
      [event attributeDescriptorForKeyword:keySenderPIDAttr].int32Value;
  NSRunningApplication* app =
      pid > 0 ? [NSRunningApplication
                    runningApplicationWithProcessIdentifier:pid]
              : nil;
  if (app.bundleIdentifier) {
    sender.id = base::SysNSStringToUTF8(app.bundleIdentifier);
    sender.name = base::SysNSStringToUTF8(app.localizedName);
    sender.when = base::TimeTicks::Now();
  }
  LastSender() = std::move(sender);
}

bool RouteExternalLink(const GURL& url, Profile* profile) {
  if (!url.SchemeIsHTTPOrHTTPS() || profile->IsOffTheRecord() ||
      profile->IsNewProfile()) {
    return false;
  }
  const Sender& sender = LastSender();
  const bool known = !sender.id.empty() &&
                     base::TimeTicks::Now() - sender.when < kSenderLasts;
  base::DictValue answer = RouteShellLink(
      base::DictValue()
          .Set("url", url.spec())
          .Set("inside", false)
          .Set("app", known ? sender.id : std::string())
          .Set("appName", known ? sender.name : std::string()));
  return Open(LastWindow(), profile, url, std::move(answer));
}

void AddLinkRuleThrottle(content::NavigationThrottleRegistry& registry) {
  content::NavigationHandle& handle = registry.GetNavigationHandle();
  if (!handle.IsInPrimaryMainFrame() || handle.IsSameDocument() ||
      !handle.IsRendererInitiated() || !handle.HasUserGesture() ||
      handle.IsFormSubmission() || handle.IsPost() || handle.IsHistory() ||
      !handle.GetURL().SchemeIsHTTPOrHTTPS() ||
      !ui::PageTransitionCoreTypeIs(handle.GetPageTransition(),
                                    ui::PAGE_TRANSITION_LINK)) {
    return;
  }
  const bool by_rule =
      LeavesSite(handle) &&
      !handle.GetWebContents()->GetBrowserContext()->IsOffTheRecord() &&
      SettingIs(@"MerlinShell.linkRulesInside", @"on");
  if (by_rule || KeepsPage(handle.GetWebContents())) {
    registry.AddThrottle(std::make_unique<LinkRule>(registry));
  }
}

}  // namespace modal_browser
