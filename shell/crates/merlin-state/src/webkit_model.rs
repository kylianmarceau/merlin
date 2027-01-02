//! The rules for tabs shown in WebKit, without native code
//! (`state/webkitModel.ts`). Chromium keeps owning every tab: its place, ID
//! and history before the site. When a tab reaches a site that opens in
//! WebKit, the shell loads it in a WebKit page, moves Chromium's own tab
//! back off the site, and shows the WebKit page, with its title and
//! address, in the tab's place.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use merlin_protocol::types::{FindState, Zoom};
use merlin_protocol::vocabulary::{Security, TabCapture};
use merlin_protocol::{Snapshot, Tab, TabEngine};

use crate::ShellPrefs;
use crate::engines::{PageEngine, engine_for_sites, site_of};
use crate::format::is_start_url;
use crate::private_site_prefs::{private_session, site_engines};
use crate::sign_in::{looks_like_sign_in, same_site};

/// Which engine shows a URL in this window.
pub fn routing<'a>(snapshot: &Snapshot, prefs: &'a ShellPrefs) -> impl Fn(&str) -> PageEngine + use<'a> {
    let sites = site_engines(prefs, private_session(Some(snapshot)).as_deref());
    move |url| engine_for_sites(url, sites, prefs.protected_video_in_webkit)
}

/// Remember a strip whose tabs all belong to Chromium. The store already
/// shares unchanged rows. Borrow its old snapshot while it is available,
/// without holding any tabs or private site preferences open.
#[derive(Debug, Default)]
pub struct ChromiumRoutes {
    snapshot: Weak<Snapshot>,
    prefs: Weak<ShellPrefs>,
}

impl ChromiumRoutes {
    /// Only useful when the app has no WebKit pages to reconcile. A restore
    /// always needs a decision, even if the answer is to decline it.
    pub fn all_chromium(&mut self, snapshot: &Arc<Snapshot>, prefs: &Arc<ShellPrefs>) -> bool {
        let choices = Arc::downgrade(prefs);
        let previous = self.snapshot.upgrade().filter(|old| {
            self.prefs.ptr_eq(&choices)
                && old.private == snapshot.private
                && old.private_data == snapshot.private_data
                && old.window_id == snapshot.window_id
        });
        let engine_of = routing(snapshot, prefs);
        for (i, tab) in snapshot.tabs.iter().enumerate() {
            if previous.as_ref().and_then(|s| s.tabs.get(i)).is_some_and(|prior| Arc::ptr_eq(tab, prior)) {
                continue;
            }
            if tab.restore_in_web_kit.is_some() || engine_of(&tab.url) == PageEngine::Webkit {
                return false;
            }
        }
        self.snapshot = Arc::downgrade(snapshot);
        self.prefs = choices;
        true
    }
}

/// The shell's WebKit page for one of Chromium's tabs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebKitTab {
    pub toolbar_hidden: Option<bool>,
    /// A GET the person can explicitly retry in Chromium, while still on the
    /// page that requested it.
    pub download_url: Option<String>,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub crashed: bool,
    pub color: Option<String>,
    pub surface: Option<String>,
    /// How large the page is, in per cent; 0 before it has said.
    pub zoom: f64,
    /// Everything on it came over HTTPS.
    pub secure: bool,
    pub muted: bool,
    /// Something on it plays, or can.
    pub media: bool,
    pub capture: Option<TabCapture>,
    /// Its find bar, while it is out.
    pub find: Option<FindState>,
    /// The page's icon as a data URL, and the favicon key it is shown under.
    pub favicon: Option<String>,
    pub favicon_key: Option<String>,
    /// The window that has the tab now.
    pub window_id: String,
    /// The pinned page was closed and will load again when selected.
    pub asleep: bool,
    /// Its WebKit view awaits selection. A restored overlay already has a
    /// base. An unopened workspace or import entry still has its own URL.
    pub deferred: bool,
    /// What Chromium's own tab shows behind the WebKit page once it has left
    /// the site: the page before it, or the start page. `None` until it has.
    pub base: Option<String>,
    /// `Tab::opened` when it settled there: more since means the person asked
    /// for a page, maybe the very one behind.
    pub base_opened: u32,
    /// The page itself went to a site that isn't WebKit's, to sign in there or
    /// pay, and is expected back. Both halves need the same cookies, so the
    /// tab stays in WebKit meanwhile.
    pub detour: bool,
    /// When the shell last asked Chromium to leave the site, in ms.
    pub leaving_since: f64,
    /// How many times it has asked Chromium to go back or to a blank page since.
    pub leave_tries: u32,
}

/// Both menus and pressure events spare live views and protected tabs. Each
/// engine checks its own media, forms and capture state again at discard.
pub fn can_sleep_tab(tab: &Tab, active_id: Option<&str>) -> bool {
    can_sleep_page(tab, active_id, &tab.url, tab.loading)
}

/// Check the actual page's navigation state with the owning tab's guards.
/// Chromium can have a different page behind a live WebKit view.
pub fn can_sleep_page(tab: &Tab, active_id: Option<&str>, url: &str, loading: bool) -> bool {
    Some(tab.id.as_str()) != active_id
        && tab.shared_from.is_none()
        && tab.split.is_none()
        && !tab.pinned
        && tab.keep_awake == Some(false)
        && tab.discarded != Some(true)
        && !tab.audible
        && !tab.media.as_ref().is_some_and(|media| media.playing)
        && !loading
        && site_of(url).is_some()
}

/// Time since a live WebKit page left the foreground. Track the transition
/// instead of the last snapshot so a long, quiet visit also gets a grace period.
#[derive(Debug, Default)]
pub struct BackgroundAge(Option<std::time::Instant>);

impl BackgroundAge {
    pub fn observe(&mut self, visible: bool, now: std::time::Instant) {
        if visible {
            self.0 = None;
        } else {
            self.0.get_or_insert(now);
        }
    }

    /// Critical pressure skips only the grace period. The page and media
    /// protections still apply. Longer background times sort first.
    pub fn eligible_since(&self, now: std::time::Instant, critical: bool) -> Option<std::time::Instant> {
        self.0.filter(|since| critical || now.saturating_duration_since(*since).as_secs() >= 60)
    }
}

/// How long Chromium has to settle on the site before the shell asks again.
pub const LEAVE_TIMEOUT_MS: f64 = 3000.0;
/// After this many tries a tab with no page before the site goes to a blank
/// page, even mid-load.
const BLANK_AFTER_TRIES: u32 = 2;

/// How Chromium's tab leaves a WebKit site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Back,
    Blank,
    /// Stop a load that may not have committed.
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    None,
    /// Preserve the entry Chromium has prepared until it is visible.
    Defer,
    /// Show the tab in WebKit at the address, then move Chromium's tab off it.
    Open(String),
    /// Chromium has left the site; this is where it is now.
    Settle(String),
    /// Chromium is on the site: go back to the page before it, or to a blank
    /// page if it has none, or stop a load that may not have committed.
    Leave(Leave),
    /// Chromium went to another WebKit site (Forward, say): WebKit loads it,
    /// Chromium leaves again.
    Follow(String),
    /// Chromium went elsewhere by itself (Back, a bookmark, a command): its
    /// page shows again.
    Close,
    /// The session restored a tab that showed this page in WebKit;
    /// Chromium's tab is already on the page before it. Show it in WebKit
    /// again.
    Restore {
        url: String,
        title: String,
    },
    /// A restored WebKit page whose site now opens in Chromium: load it there.
    Decline(String),
    /// The tab belongs in Chromium now: WebKit's page closes and Chromium
    /// shows the address, loading it if its tab isn't there already. For an
    /// address the person went to (the field, a bookmark, a command,
    /// browserctl), and for a WebKit page whose site the preferences now
    /// open in Chromium.
    Migrate(String),
}

/// A pending workspace entry still belongs to Chromium. Evaluate its
/// current address and preferences again at selection, including selection
/// in the other pane of a split. A normal background link opens immediately.
pub fn decide_visible(
    tab: &Tab,
    wk: Option<&WebKitTab>,
    visible: bool,
    engine_of: impl Fn(&str) -> PageEngine,
    now: f64,
) -> Step {
    let pending = wk.filter(|wk| wk.deferred && wk.base.is_none());
    if pending.is_none() && (wk.is_some() || visible || tab.deferred_load != Some(true)) {
        return decide(tab, wk, engine_of, now);
    }
    match decide(tab, None, engine_of, now) {
        Step::Open(url) if !visible && tab.deferred_load == Some(true) => {
            if pending.is_some_and(|wk| wk.url == url && wk.title == tab.title) { Step::None } else { Step::Defer }
        }
        Step::None if pending.is_some() => Step::Close,
        step => step,
    }
}

/// What to do about one of Chromium's tabs, given the shell's WebKit page
/// for it, if any.
pub fn decide(tab: &Tab, wk: Option<&WebKitTab>, engine_of: impl Fn(&str) -> PageEngine, now: f64) -> Step {
    let wanted = || engine_of(&tab.url) == PageEngine::Webkit;
    let Some(wk) = wk else {
        if let Some(restore) = &tab.restore_in_web_kit {
            return if engine_of(&restore.url) == PageEngine::Webkit {
                Step::Restore { url: restore.url.clone(), title: restore.title.clone() }
            } else {
                Step::Decline(restore.url.clone())
            };
        }
        return if wanted() && tab.crashed != Some(true) { Step::Open(tab.url.clone()) } else { Step::None };
    };
    let Some(base) = &wk.base else {
        if !wanted() {
            return Step::Settle(tab.url.clone());
        }
        // A navigation Chromium hasn't committed shows its address too, but
        // has no page to go back from yet: wait until it has loaded, or for
        // a while.
        let settled = !tab.loading && wk.leave_tries == 0;
        if !settled && now - wk.leaving_since <= LEAVE_TIMEOUT_MS {
            return Step::None;
        }
        // Still loading after a while: it may not have committed, and Back
        // would then skip the page before it. Stop it first; go back on the
        // next try.
        if tab.loading && wk.leave_tries == 0 {
            return Step::Leave(Leave::Stop);
        }
        if tab.can_go_back {
            return Step::Leave(Leave::Back);
        }
        return Step::Leave(if tab.loading && wk.leave_tries < BLANK_AFTER_TRIES { Leave::Stop } else { Leave::Blank });
    };
    if tab.url == *base {
        // Chromium's page was made again and counts from the start.
        let opened = tab.opened.unwrap_or(0);
        if opened < wk.base_opened {
            return Step::Settle(tab.url.clone());
        }
        // The person asked for the page that waits behind WebKit's. A blank
        // one is only where the shell sent Chromium.
        if opened > wk.base_opened && !is_start_url(Some(base)) {
            return Step::Migrate(tab.url.clone());
        }
        // The preferences changed and WebKit's page now opens in Chromium:
        // it moves now.
        return if !wk.url.is_empty() && !wk.detour && engine_of(&wk.url) != PageEngine::Webkit {
            Step::Migrate(wk.url.clone())
        } else {
            Step::None
        };
    }
    if wanted() {
        return Step::Follow(tab.url.clone());
    }
    // Merlin started this navigation for the person: it shows, wherever it is.
    if tab.user_initiated == Some(true) {
        return Step::Migrate(tab.url.clone());
    }
    // The page behind changed its own address (a script, a redirect, the
    // start page's own address): still the same page as far as the person
    // can tell.
    let same = if is_start_url(Some(&tab.url)) { is_start_url(Some(base)) } else { site_of(&tab.url) == site_of(base) };
    if same { Step::Settle(tab.url.clone()) } else { Step::Close }
}

/// Whether a WebKit page that now shows `url`, which opens in Chromium, stays
/// in WebKit. `clicked`: the person chose a link, rather than the page going
/// there by itself, with a form, a redirect or a script.
pub fn stays_in_webkit(wk: &WebKitTab, url: &str, clicked: bool) -> bool {
    !clicked || looks_like_sign_in(url) || (wk.detour && same_site(&wk.url, url))
}

/// Whether Back on a WebKit page with no history of its own goes to a page
/// of Chromium's.
pub fn back_leaves_webkit(wk: &WebKitTab) -> bool {
    !wk.can_go_back && wk.base.as_deref().is_some_and(|base| !is_start_url(Some(base)))
}

fn host_title(url: &str) -> String {
    let Some(site) = site_of(url) else { return url.to_owned() };
    let host = site.strip_prefix("https://").or_else(|| site.strip_prefix("http://")).unwrap_or(&site);
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// One of Chromium's tabs as its WebKit page shows it.
pub fn overlay_tab(tab: &Tab, wk: &WebKitTab) -> Tab {
    if wk.deferred && wk.base.is_none() {
        // The saved title, icon and address all describe this same page.
        return Tab { engine: Some(TabEngine::Webkit), ..tab.clone() };
    }
    let url = if wk.url.is_empty() { tab.url.clone() } else { wk.url.clone() };
    Tab {
        title: if wk.title.is_empty() { host_title(&url) } else { wk.title.clone() },
        loading: wk.loading,
        crashed: Some(wk.crashed),
        can_go_back: wk.can_go_back || back_leaves_webkit(wk),
        can_go_forward: wk.can_go_forward,
        // Chromium's tab behind is on another page, or the start page; none
        // of its state shows.
        audible: false,
        capture: wk.capture,
        start: Some(false),
        discarded: Some(wk.asleep || wk.deferred),
        toolbar_hidden: wk.toolbar_hidden,
        color: wk.color.clone(),
        surface: wk.surface.clone(),
        favicon: Some(wk.favicon_key.clone().unwrap_or_default()),
        engine: Some(TabEngine::Webkit),
        // Nor its address formatting or security, which describe that
        // other page. WebKit says its own.
        display_url: None,
        display_host: None,
        security: page_security(wk, &url),
        zoom: (wk.zoom > 0.0).then(|| Zoom { percent: wk.zoom, default: (wk.zoom - 100.0).abs() < 0.5 }),
        muted: Some(wk.muted),
        restore_in_web_kit: None,
        user_initiated: None,
        url,
        ..tab.clone()
    }
}

/// A page still opening, asleep or gone has no connection to speak of.
fn page_security(wk: &WebKitTab, url: &str) -> Option<Security> {
    if wk.loading || wk.asleep || wk.deferred || wk.crashed {
        return Some(Security::Pending);
    }
    let scheme = url.split_once("://")?.0;
    if scheme.eq_ignore_ascii_case("https") && wk.secure {
        Some(Security::Secure)
    } else if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") {
        Some(Security::Insecure)
    } else {
        None
    }
}

/// Overlaid tabs by Chromium's tab, so unchanged rows keep their objects as
/// the store keeps them.
#[derive(Debug, Default)]
pub struct OverlayCache(HashMap<String, Overlaid>);

/// Chromium's tab and WebKit's page, and the tab they made.
#[derive(Debug)]
struct Overlaid {
    index: usize,
    source: Arc<Tab>,
    page: Arc<WebKitTab>,
    shown: Arc<Tab>,
}

/// The snapshot with WebKit's pages in their tabs' places, or `None` when
/// no tab has one.
pub fn overlay_snapshot(
    snapshot: &Snapshot,
    pages: &HashMap<String, Arc<WebKitTab>>,
    cache: &mut OverlayCache,
) -> Option<Snapshot> {
    if pages.is_empty() {
        cache.0.clear();
        return None;
    }
    let mut result = None;
    for (index, tab) in snapshot.tabs.iter().enumerate() {
        let Some(wk) = pages.get(&tab.id) else { continue };
        let shown = if let Some(kept) = cache.0.get_mut(&tab.id)
            && Arc::ptr_eq(&kept.source, tab)
            && Arc::ptr_eq(&kept.page, wk)
        {
            kept.index = index;
            kept.shown.clone()
        } else {
            let shown = Arc::new(overlay_tab(tab, wk));
            cache.0.insert(tab.id.clone(), Overlaid { index, source: tab.clone(), page: wk.clone(), shown: shown.clone() });
            shown
        };
        result.get_or_insert_with(|| snapshot.clone()).tabs[index] = shown;
    }
    // WebKit's find bar, in place of the one over Chromium's hidden page.
    if let Some(wk) = snapshot.active_tab_id.as_ref().and_then(|id| pages.get(id))
        && let Some(result) = &mut result
    {
        result.find.clone_from(&wk.find);
    }
    // A transferred tab can remain in the shared pages even after this
    // window no longer shows it.
    cache.0.retain(|id, entry| pages.contains_key(id) && snapshot.tabs.get(entry.index).is_some_and(|tab| &tab.id == id));
    result
}

/// A short, stable key for an icon's data URL.
pub fn icon_key(data_url: &str) -> String {
    let mut hash: u32 = 5381;
    let mut length: u32 = 0;
    for unit in data_url.encode_utf16() {
        hash = hash.wrapping_mul(33) ^ u32::from(unit);
        length += 1;
    }
    format!("webkit:{}:{}", base36(hash), base36(length))
}

fn base36(mut value: u32) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;
        if value == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// What native code is told a WebKit tab shows (`tabs.setEngineOverlay`):
/// its address and title, or `None` when it shows no web page yet.
pub fn engine_overlay(wk: Option<&WebKitTab>) -> Option<(&str, &str)> {
    let wk = wk?;
    // Chromium already knows the saved URL. An overlay here would turn
    // the unopened entry into its own Back destination on a restart.
    if wk.deferred && wk.base.is_none() {
        return None;
    }
    let url = wk.url.as_str();
    (url.get(..8).is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
        || url.get(..7).is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://")))
    .then_some((url, wk.title.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::{EnginePrefs, SiteEngines, engine_for};
    use crate::testing::snapshot_value;
    use merlin_protocol::vocabulary::Security;
    use merlin_protocol::{RestoreInWebKit, TabMedia};

    fn engine_of(url: &str) -> PageEngine {
        engine_for(url, &EnginePrefs { protected_video_in_webkit: true, site_engines: SiteEngines::new() })
    }

    fn chromium(url: &str) -> PageEngine {
        engine_for(url, &EnginePrefs { protected_video_in_webkit: false, site_engines: SiteEngines::new() })
    }

    #[test]
    fn chromium_routes_recheck_changed_rows_restores_and_preferences() {
        let mut routes = ChromiumRoutes::default();
        let mut prefs = Arc::new(ShellPrefs::default());
        let mut original = snapshot_value();
        original.tabs = vec![Arc::new(tab("https://a.test/")), Arc::new(crate::testing::tab("b"))];
        let original = Arc::new(original);
        assert!(routes.all_chromium(&original, &prefs));
        let mut changed = original.clone();
        Arc::make_mut(&mut Arc::make_mut(&mut changed).tabs[1]).url = "https://www.netflix.com/watch/1".into();
        assert!(!routes.all_chromium(&changed, &prefs));
        let mut restored = original.clone();
        Arc::make_mut(&mut Arc::make_mut(&mut restored).tabs[0]).restore_in_web_kit =
            Some(RestoreInWebKit { url: "https://a.test/".into(), title: "Chromium".into() });
        assert!(!routes.all_chromium(&restored, &prefs));
        Arc::make_mut(&mut prefs).site_engines.insert("https://a.test".into(), PageEngine::Webkit);
        assert!(!routes.all_chromium(&original, &prefs));
        drop(original);
        assert!(routes.snapshot.upgrade().is_none());
    }

    #[test]
    fn sharing_rows_does_not_share_private_engine_choices() {
        let mut routes = ChromiumRoutes::default();
        let mut prefs = ShellPrefs::default();
        prefs.private_sessions.entry("other".into()).or_default().site_engines =
            Some(SiteEngines::from([("https://a.test".into(), PageEngine::Webkit)]));
        let prefs = Arc::new(prefs);
        let mut first = snapshot_value();
        first.tabs = vec![Arc::new(tab("https://a.test/"))];
        first.private = true;
        let first = Arc::new(first);
        assert!(routes.all_chromium(&first, &prefs));
        let other = Arc::new(Snapshot { private_data: Some("other".into()), ..(*first).clone() });
        assert!(!routes.all_chromium(&other, &prefs));
    }

    fn tab(url: &str) -> Tab {
        Tab { id: "t".into(), title: "Chromium".into(), url: url.into(), ..Tab::default() }
    }

    fn with(url: &str, change: impl FnOnce(&mut Tab)) -> Tab {
        let mut tab = tab(url);
        change(&mut tab);
        tab
    }

    fn wk() -> WebKitTab {
        WebKitTab {
            url: "https://www.netflix.com/".into(),
            title: "Netflix".into(),
            window_id: "w".into(),
            base: Some("https://www.google.com/search?q=netflix".into()),
            ..WebKitTab::default()
        }
    }

    fn open(url: &str) -> Step {
        Step::Open(url.into())
    }

    #[test]
    fn a_tab_reaching_a_webkit_site_opens_in_webkit_others_are_left_alone() {
        assert_eq!(decide(&tab("https://www.netflix.com/"), None, engine_of, 0.0), open("https://www.netflix.com/"));
        assert_eq!(decide(&tab("https://example.com/"), None, engine_of, 0.0), Step::None);
        assert_eq!(decide(&with("https://www.netflix.com/", |t| t.crashed = Some(true)), None, engine_of, 0.0), Step::None);
    }

    #[test]
    fn only_unopened_background_entries_wait_for_selection_and_recheck_routing() {
        let url = "https://www.netflix.com/";
        let mut entry = tab(url);
        let mut wire = serde_json::to_value(&entry).unwrap();
        assert!(wire.get("deferredLoad").is_none());
        assert_eq!(decide_visible(&entry, None, false, engine_of, 0.0), open(url));
        wire["deferredLoad"] = true.into();
        entry = serde_json::from_value(wire).unwrap();
        entry.favicon = Some("saved".into());
        assert_eq!(decide_visible(&entry, None, false, engine_of, 0.0), Step::Defer);
        assert_eq!(decide_visible(&entry, None, true, engine_of, 0.0), open(url));
        let page = WebKitTab { deferred: true, url: entry.url.clone(), title: entry.title.clone(), ..Default::default() };
        assert_eq!(engine_overlay(Some(&page)), None);
        let shown = overlay_tab(&entry, &page);
        assert_eq!(shown.title, entry.title);
        assert_eq!(shown.favicon, entry.favicon);
        assert_eq!(shown.discarded, entry.discarded);
        assert_eq!(decide_visible(&entry, Some(&page), false, engine_of, 5000.0), Step::None);
        assert_eq!(decide_visible(&entry, Some(&page), true, engine_of, 5000.0), open(url));
        assert_eq!(decide_visible(&entry, Some(&page), false, chromium, 5000.0), Step::Close);
        entry.deferred_load = None;
        assert_eq!(decide_visible(&entry, Some(&page), false, engine_of, 5000.0), open(url));
    }

    #[test]
    fn webkit_waits_for_chromium_to_leave_the_site_then_remembers_where_it_went() {
        let leaving = WebKitTab { base: None, leaving_since: 1000.0, ..wk() };
        let tries = |n: u32| WebKitTab { leave_tries: n, ..leaving.clone() };
        let later = 1000.0 + LEAVE_TIMEOUT_MS + 1.0;
        let settle = |url: &str| Step::Settle(url.into());
        assert_eq!(decide(&tab("https://www.google.com/"), Some(&leaving), engine_of, 1500.0), settle("https://www.google.com/"));
        assert_eq!(decide(&tab(""), Some(&leaving), engine_of, 1500.0), settle(""));
        // Still loading: maybe not committed, so no Back yet.
        let loading = with("https://www.netflix.com/", |t| {
            t.loading = true;
            t.can_go_back = true;
        });
        assert_eq!(decide(&loading, Some(&leaving), engine_of, 1500.0), Step::None);
        assert_eq!(decide(&loading, Some(&leaving), engine_of, later), Step::Leave(Leave::Stop));
        assert_eq!(decide(&loading, Some(&tries(1)), engine_of, later), Step::Leave(Leave::Back));
        // Loaded in Chromium: back to the page before at once, or a blank page if there is none.
        let back = with("https://www.netflix.com/", |t| t.can_go_back = true);
        assert_eq!(decide(&back, Some(&leaving), engine_of, 1500.0), Step::Leave(Leave::Back));
        assert_eq!(decide(&tab("https://www.netflix.com/"), Some(&leaving), engine_of, 1500.0), Step::Leave(Leave::Blank));
        // Once asked, it waits before asking again.
        let asked = WebKitTab { leave_tries: 1, leaving_since: 1400.0, ..leaving.clone() };
        assert_eq!(decide(&back, Some(&asked), engine_of, 1500.0), Step::None);
        let pending = with("https://www.netflix.com/", |t| t.loading = true);
        assert_eq!(decide(&pending, Some(&tries(1)), engine_of, later), Step::Leave(Leave::Stop));
        assert_eq!(decide(&pending, Some(&tries(2)), engine_of, later), Step::Leave(Leave::Blank));
    }

    #[test]
    fn chromium_navigating_by_itself_takes_the_tab_back_or_webkit_follows_it_to_another_webkit_site() {
        let shown = wk();
        let base = shown.base.clone().unwrap();
        assert_eq!(decide(&tab(&base), Some(&shown), engine_of, 0.0), Step::None);
        // The same site changing its address is not leaving.
        let other = "https://www.google.com/search?q=other";
        assert_eq!(decide(&tab(other), Some(&shown), engine_of, 0.0), Step::Settle(other.into()));
        assert_eq!(decide(&tab("https://example.com/"), Some(&shown), engine_of, 0.0), Step::Close);
        let title = "https://www.netflix.com/title/1";
        assert_eq!(decide(&tab(title), Some(&shown), engine_of, 0.0), Step::Follow(title.into()));
        let from_start = WebKitTab { base: Some("about:blank".into()), ..wk() };
        assert_eq!(decide(&tab(""), Some(&from_start), engine_of, 0.0), Step::Settle(String::new()));
        assert_eq!(decide(&tab("https://example.com/"), Some(&from_start), engine_of, 0.0), Step::Close);
    }

    #[test]
    fn back_leaves_webkit_only_for_a_page_of_chromiums_never_for_the_start_page() {
        assert!(back_leaves_webkit(&wk()));
        assert!(!back_leaves_webkit(&WebKitTab { can_go_back: true, ..wk() }));
        assert!(!back_leaves_webkit(&WebKitTab { base: Some("about:blank".into()), ..wk() }));
        assert!(!back_leaves_webkit(&WebKitTab { base: None, ..wk() }));
        assert!(overlay_tab(&tab("https://www.google.com/"), &wk()).can_go_back);
        assert!(!overlay_tab(&tab(""), &WebKitTab { base: Some(String::new()), ..wk() }).can_go_back);
    }

    #[test]
    fn a_webkit_tab_shows_webkits_page_none_of_chromiums() {
        let behind = with("https://www.google.com/", |t| {
            t.audible = true;
            t.color = Some("#FFFFFF".into());
            t.start = Some(true);
            t.favicon = Some("chromium-key".into());
            t.display_url = Some("google.com".into());
            t.display_host = Some("google.com".into());
            t.security = Some(Security::Secure);
            t.zoom = Some(Zoom { percent: 150.0, default: false });
            t.muted = Some(true);
        });
        let shown =
            overlay_tab(&behind, &WebKitTab { title: String::new(), color: None, favicon_key: Some("webkit:x".into()), ..wk() });
        // Chromium's formatting and lock describe its own page, not WebKit's.
        assert_eq!(shown.display_url, None);
        assert_eq!(shown.display_host, None);
        assert_eq!(shown.security, Some(Security::Insecure));
        assert_eq!((shown.zoom.is_none(), shown.muted), (true, Some(false)));
        assert_eq!(shown.url, "https://www.netflix.com/");
        assert_eq!(shown.title, "netflix.com");
        assert_eq!(shown.engine, Some(TabEngine::Webkit));
        assert!(!shown.audible);
        assert_eq!(shown.start, Some(false));
        assert_eq!(shown.color, None);
        assert_eq!(shown.favicon.as_deref(), Some("webkit:x"));
    }

    #[test]
    fn a_webkit_tab_says_its_own_connection_and_size() {
        let shown = |wk: WebKitTab| overlay_tab(&tab("https://www.google.com/"), &wk);
        let settled = WebKitTab { secure: true, zoom: 110.0, muted: true, ..wk() };
        assert_eq!(shown(settled.clone()).security, Some(Security::Secure));
        assert_eq!(shown(settled.clone()).zoom, Some(Zoom { percent: 110.0, default: false }));
        assert_eq!(shown(settled.clone()).muted, Some(true));
        // Not yet known, and not secure without HTTPS however it answers.
        assert_eq!(shown(WebKitTab { loading: true, ..settled.clone() }).security, Some(Security::Pending));
        assert_eq!(shown(WebKitTab { url: "http://www.netflix.com/".into(), ..settled }).security, Some(Security::Insecure));
    }

    #[test]
    fn the_find_bar_is_the_active_pages() {
        let find = |text: &str| FindState {
            visible: true,
            text: text.into(),
            matches: 2.0,
            ordinal: 1.0,
            focus: 1.0,
            hops: 0.0,
            place: None,
        };
        let tabs = ["a", "b"].map(|id| Arc::new(Tab { id: id.into(), ..tab("https://www.google.com/") }));
        let snapshot = |active: &str| Snapshot {
            tabs: tabs.to_vec(),
            active_tab_id: Some(active.into()),
            find: Some(find("behind")),
            ..snapshot_value()
        };
        let pages = HashMap::from([("a".to_owned(), Arc::new(WebKitTab { find: Some(find("here")), ..wk() }))]);
        let shown = |active: &str| overlay_snapshot(&snapshot(active), &pages, &mut OverlayCache::default()).unwrap().find;
        assert_eq!(shown("a"), Some(find("here")));
        assert_eq!(shown("b"), Some(find("behind")));
    }

    #[test]
    fn overlaid_snapshots_keep_unchanged_objects() {
        let plain = Arc::new(Tab { id: "a".into(), ..tab("https://example.com/") });
        let moved = Arc::new(Tab { id: "b".into(), ..tab("https://www.google.com/") });
        let snapshot = Snapshot { tabs: vec![plain.clone(), moved], ..snapshot_value() };
        let mut cache = OverlayCache::default();
        assert!(overlay_snapshot(&snapshot, &HashMap::new(), &mut cache).is_none());
        let page = Arc::new(wk());
        let pages = HashMap::from([("b".to_owned(), page.clone())]);
        let first = overlay_snapshot(&snapshot, &pages, &mut cache).unwrap();
        let second = overlay_snapshot(&snapshot, &pages, &mut cache).unwrap();
        assert!(Arc::ptr_eq(&first.tabs[0], &plain));
        assert!(Arc::ptr_eq(&first.tabs[1], &second.tabs[1]));
        let renamed = HashMap::from([("b".to_owned(), Arc::new(WebKitTab { title: "New".into(), ..wk() }))]);
        assert!(!Arc::ptr_eq(&overlay_snapshot(&snapshot, &renamed, &mut cache).unwrap().tabs[1], &first.tabs[1]));
        let mut reordered = snapshot.clone();
        reordered.tabs.reverse();
        assert!(overlay_snapshot(&reordered, &pages, &mut cache).is_some());
        assert_eq!(cache.0.len(), 1);
        reordered.tabs.remove(0);
        assert!(overlay_snapshot(&reordered, &pages, &mut cache).is_none());
        assert!(cache.0.is_empty());
        assert!(overlay_snapshot(&snapshot, &pages, &mut cache).is_some());
        assert!(overlay_snapshot(&snapshot, &HashMap::new(), &mut cache).is_none());
        assert!(cache.0.is_empty());
    }

    #[test]
    fn icon_keys_are_stable_and_tell_icons_apart() {
        assert_eq!(icon_key("data:image/png;base64,AAAA"), icon_key("data:image/png;base64,AAAA"));
        assert_ne!(icon_key("data:image/png;base64,AAAA"), icon_key("data:image/png;base64,AAAB"));
        assert!(icon_key("data:x").starts_with("webkit:"));
        // Keys computed by the React shell's own code, so favicons cached
        // under them still match: UTF-16 units, wrapping at 32 bits.
        assert_eq!(icon_key("data:x"), "webkit:igyjo7:6");
        assert_eq!(icon_key("data:é😀"), "webkit:dan4yj:8");
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        assert_eq!(icon_key(png), "webkit:1jh4pxx:3a");
    }

    #[test]
    fn a_tab_restored_showing_webkit_shows_it_again_unless_its_site_now_opens_in_chromium() {
        let restored = with("https://www.google.com/search?q=netflix", |t| {
            t.restore_in_web_kit =
                Some(RestoreInWebKit { url: "https://www.netflix.com/watch/1".into(), title: "Netflix".into() });
        });
        assert_eq!(
            decide(&restored, None, engine_of, 0.0),
            Step::Restore { url: "https://www.netflix.com/watch/1".into(), title: "Netflix".into() }
        );
        assert_eq!(decide(&restored, None, chromium, 0.0), Step::Decline("https://www.netflix.com/watch/1".into()));
        // Once shown, the hint left in the snapshot until native code hears changes nothing.
        let shown = WebKitTab { base: Some(restored.url.clone()), ..wk() };
        assert_eq!(decide(&restored, Some(&shown), engine_of, 0.0), Step::None);
        assert_eq!(overlay_tab(&restored, &wk()).restore_in_web_kit, None);
    }

    #[test]
    fn native_code_hears_what_a_webkit_tab_shows_once_it_shows_a_web_page() {
        let page = WebKitTab { url: "https://www.netflix.com/watch/1".into(), title: "Netflix".into(), ..wk() };
        assert_eq!(engine_overlay(Some(&page)), Some(("https://www.netflix.com/watch/1", "Netflix")));
        assert_eq!(engine_overlay(Some(&WebKitTab { url: String::new(), ..wk() })), None);
        assert_eq!(engine_overlay(None), None);
    }

    // The Codex audit's replays (M15, M16), with what they now give.
    #[test]
    fn m15_a_settled_webkit_tab_moves_to_chromium_as_soon_as_its_site_no_longer_opens_in_webkit() {
        let shown = WebKitTab {
            url: "https://www.netflix.com/watch/123".into(),
            base: Some("https://example.org/previous".into()),
            ..wk()
        };
        let previous = tab("https://example.org/previous");
        let migrate = Step::Migrate("https://www.netflix.com/watch/123".into());
        assert_eq!(decide(&previous, Some(&shown), chromium, 0.0), migrate);
        let moved_by_hand = |url: &str| {
            let site_engines = SiteEngines::from([("https://www.netflix.com".to_owned(), PageEngine::Chromium)]);
            engine_for(url, &EnginePrefs { protected_video_in_webkit: true, site_engines })
        };
        assert_eq!(decide(&previous, Some(&shown), moved_by_hand, 0.0), migrate);
        // Unchanged preferences leave it alone.
        assert_eq!(decide(&previous, Some(&shown), engine_of, 0.0), Step::None);
    }

    #[test]
    fn m16_a_navigation_the_person_starts_behind_webkit_shows_even_on_the_page_befores_site() {
        let shown = WebKitTab {
            url: "https://www.netflix.com/watch/123".into(),
            base: Some("https://example.org/previous".into()),
            ..wk()
        };
        let person = |url: &str| with(url, |t| t.user_initiated = Some(true));
        assert_eq!(
            decide(&person("https://example.org/new-bookmark"), Some(&shown), engine_of, 0.0),
            Step::Migrate("https://example.org/new-bookmark".into())
        );
        // The page before changing its own address is still the page before.
        assert_eq!(
            decide(&tab("https://example.org/previous#top"), Some(&shown), engine_of, 0.0),
            Step::Settle("https://example.org/previous#top".into())
        );
        // To another WebKit site, WebKit follows either way.
        assert_eq!(
            decide(&person("https://www.netflix.com/title/9"), Some(&shown), engine_of, 0.0),
            Step::Follow("https://www.netflix.com/title/9".into())
        );
    }

    #[test]
    fn signing_in_on_another_site_stays_in_webkit_and_comes_back() {
        let behind = tab("https://www.google.com/search?q=netflix");
        let amazon = "https://www.amazon.co.za/ap/signin?openid.return_to=https%3A%2F%2Fwww.primevideo.com%2Fauth%2Freturn";
        let prime = WebKitTab { url: "https://www.primevideo.com/".into(), ..wk() };
        // "Sign in" is a link, and so is what it redirects to.
        assert!(stays_in_webkit(&prime, amazon, true));
        let away = WebKitTab { url: amazon.into(), detour: true, ..wk() };
        assert_eq!(decide(&behind, Some(&away), engine_of, 0.0), Step::None);
        // Its form, a code to type in, and help on the same site.
        assert!(stays_in_webkit(&away, "https://www.amazon.co.za/ap/cvf/approval", false));
        assert!(stays_in_webkit(&away, "https://www.amazon.co.za/gp/help/customer", true));
        // A link to somewhere else entirely goes where it always did.
        assert!(!stays_in_webkit(&away, "https://twitter.com/primevideo", true));
        assert!(!stays_in_webkit(&prime, "https://twitter.com/primevideo", true));
        let left = WebKitTab { url: "https://twitter.com/primevideo".into(), ..wk() };
        assert_eq!(decide(&behind, Some(&left), engine_of, 0.0), Step::Migrate("https://twitter.com/primevideo".into()));
        // What the person goes to by hand still leaves WebKit.
        let typed = with("https://example.com/", |t| t.user_initiated = Some(true));
        assert_eq!(decide(&typed, Some(&away), engine_of, 0.0), Step::Migrate("https://example.com/".into()));
    }

    #[test]
    fn asking_for_the_page_behind_webkit_shows_it() {
        let shown = WebKitTab { base_opened: 1, ..wk() };
        let url = shown.base.clone().unwrap();
        let opened = |url: &str, count: u32| with(url, |t| t.opened = Some(count));
        assert_eq!(decide(&opened(&url, 1), Some(&shown), engine_of, 0.0), Step::None);
        assert_eq!(decide(&opened(&url, 2), Some(&shown), engine_of, 0.0), Step::Migrate(url.clone()));
        // Its page was put to sleep and made again: nobody asked for it.
        assert_eq!(decide(&tab(&url), Some(&shown), engine_of, 0.0), Step::Settle(url));
        // The shell itself sends Chromium to a blank page.
        let blank = WebKitTab { base: Some("about:blank".into()), ..wk() };
        assert_eq!(decide(&opened("about:blank", 1), Some(&blank), engine_of, 0.0), Step::None);
    }

    #[test]
    fn background_age_starts_on_hide_and_resets_on_reactivation() {
        let start = std::time::Instant::now();
        let later = start + std::time::Duration::from_secs(60);
        let mut age = BackgroundAge::default();
        age.observe(true, start);
        assert!(age.eligible_since(later, true).is_none());
        age.observe(false, start);
        assert!(age.eligible_since(start, false).is_none());
        assert_eq!(age.eligible_since(start, true), Some(start));
        age.observe(false, later);
        assert_eq!(age.eligible_since(later, false), Some(start));
        age.observe(true, later);
        age.observe(false, later);
        assert!(age.eligible_since(later, false).is_none());
    }

    #[test]
    fn a_tab_can_sleep_only_after_leaving_it_and_while_its_lifecycle_is_unprotected() {
        let live = with("https://example.com/", |t| t.keep_awake = Some(false));
        assert!(can_sleep_tab(&live, Some("other")));
        assert!(!can_sleep_tab(&live, Some(&live.id)));
        assert!(!can_sleep_page(&live, Some("other"), "about:blank", false));
        assert!(!can_sleep_page(&live, Some("other"), "https://example.com/", true));
        let hidden = Tab { url: "about:blank".into(), loading: true, ..live.clone() };
        assert!(can_sleep_page(&hidden, Some("other"), "https://example.com/", false));
        assert!(!can_sleep_page(&hidden, Some(&live.id), "https://example.com/", false));
        let changes: [fn(&mut Tab); 10] = [
            |t| t.pinned = true,
            |t| t.split = Some("group".into()),
            |t| t.loading = true,
            |t| t.audible = true,
            |t| t.keep_awake = Some(true),
            |t| t.keep_awake = None,
            |t| t.discarded = Some(true),
            |t| t.url = "about:blank".into(),
            |t| t.shared_from = Some("peer".into()),
            |t| t.media = Some(TabMedia { playing: true, ..TabMedia::default() }),
        ];
        for change in changes {
            let mut tab = live.clone();
            change(&mut tab);
            assert!(!can_sleep_tab(&tab, Some("other")), "{tab:?}");
        }
        assert_eq!(overlay_tab(&live, &WebKitTab { deferred: true, ..wk() }).discarded, Some(true));
    }
}
