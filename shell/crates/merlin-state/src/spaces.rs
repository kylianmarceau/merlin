//! Spaces: sets of tabs a window shows one at a time (`state/spaces.ts`).
//!
//! Following Zen: the window's interface owns the spaces and decides which
//! tabs show, and each tab carries the ID of the space it belongs to, which
//! Chromium keeps with the session. Favourites (pinned tabs) show in every
//! space. A tab without a space yet, or whose space is gone, joins the one
//! showing. The spaces (name, icon, colour) are the same in every window;
//! each window shows its own tabs in them. A space can keep its own data
//! (cookies, history, …), as Arc's spaces have profiles.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use merlin_protocol::validate::is_space_data;
use merlin_protocol::{Snapshot, Tab};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::workspace_theme::{WorkspaceTheme, parse_workspace_theme};

/// `Space`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub id: String,
    pub name: String,
    /// An SF Symbol from [`SPACE_ICONS`], or a single emoji.
    pub icon: String,
    /// Its colour over the window; `None` uses Appearance's.
    pub theme: Option<WorkspaceTheme>,
    /// The name it is saved under on disk (`:space save`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<String>,
    /// Its data; absent for Home's ("Default").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// A confirmed deletion awaiting completion or a retry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleting: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
}

impl Space {
    /// A space with nothing but its name and icon.
    pub fn new(id: impl Into<String>, name: impl Into<String>, icon: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: icon.into(),
            theme: None,
            saved: None,
            data: None,
            deleting: false,
            closed: false,
        }
    }
}

/// The data Merlin started with: Home's, and every space's without its own.
pub const HOME_DATA: &str = "Default";

/// The data a space uses.
pub fn data_of(space: &Space) -> &str {
    space.data.as_deref().unwrap_or(HOME_DATA)
}

/// The spaces whose tabs a window holding `data` keeps; all without data.
pub fn own_spaces<'a>(spaces: &'a [Space], data: Option<&str>) -> Cow<'a, [Space]> {
    let Some(data) = data.filter(|d| !d.is_empty()) else { return Cow::Borrowed(spaces) };
    if spaces.iter().all(|s| data_of(s) == data) {
        return Cow::Borrowed(spaces);
    }
    Cow::Owned(spaces.iter().filter(|s| data_of(s) == data).cloned().collect())
}

/// Whether deleting space `id` leaves its data unused; never Home's.
pub fn data_left_unused(spaces: &[Space], id: &str) -> bool {
    let Some(space) = spaces.iter().find(|s| s.id == id) else { return false };
    if data_of(space) == HOME_DATA {
        return false;
    }
    !spaces.iter().any(|s| s.id != id && data_of(s) == data_of(space))
}

/// "Home", "Home and Work", "Home, Work and Study".
pub fn list_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The other spaces that use the same data as space `id`, by name.
pub fn sharing_with(spaces: &[Space], id: &str) -> Vec<String> {
    let Some(space) = spaces.iter().find(|s| s.id == id) else { return Vec::new() };
    spaces.iter().filter(|s| s.id != id && data_of(s) == data_of(space)).map(|s| s.name.clone()).collect()
}

/// The icons a space can take (Change Icon).
pub const SPACE_ICONS: &[&str] = &[
    "circle.fill",
    "house",
    "briefcase",
    "book",
    "graduationcap",
    "paintpalette",
    "chevron.left.forwardslash.chevron.right",
    "leaf",
    "heart",
    "star",
    "flame",
    "bolt",
    "sparkles",
    "atom",
    "cup.and.saucer",
    "music.note",
    "film",
    "gamecontroller",
    "camera",
    "cart",
    "airplane",
    "dumbbell",
    "pawprint",
    "moon",
    "sun.max",
    "globe",
    "flag",
    "calendar",
];

/// The most spaces Merlin keeps.
pub const MAX_SPACES: usize = 12;
const MAX_NAME: usize = 64;

fn is_id(value: &str) -> bool {
    (1..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A saved space's file name: letters, digits, '-', '_' and '.', starting
/// with a letter or digit, at most 64.
fn is_saved_name(value: &str) -> bool {
    let bytes = value.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn base36(mut n: u128) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A new space's ID: unique among the spaces any window will see.
pub fn new_space_id() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let counter = (COUNTER.fetch_add(1, Ordering::Relaxed) + 1) % 1296;
    let random = (now.subsec_nanos() as u128 * 2_654_435_761) % 46656;
    format!("s{}{}{}", base36(now.as_millis()), base36(counter as u128), base36(random))
}

/// The first space, for a window that has none yet.
pub fn first_space(id: Option<String>) -> Space {
    Space::new(id.unwrap_or_else(new_space_id), "Home", "house")
}

/// A name for a new space nobody named: "Space 2", "Space 3"…
pub fn next_name(spaces: &[Space]) -> String {
    let taken: HashSet<String> = spaces.iter().map(|s| s.name.to_lowercase()).collect();
    (spaces.len() + 1..).map(|n| format!("Space {n}")).find(|name| !taken.contains(&name.to_lowercase())).unwrap_or_default()
}

/// A space name as typed: trimmed, one line, at most 64 characters.
pub fn clean_name(name: &str) -> String {
    let collapsed = name.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(MAX_NAME).collect()
}

/// The file name a space would be saved under.
pub fn saved_name_for(name: &str) -> String {
    let plain: String = name.nfkd().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ' ' | '-')).collect();
    let dashed = plain.split_whitespace().collect::<Vec<_>>().join("-");
    let trimmed = dashed.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    let cut: String = trimmed.chars().take(64).collect();
    if is_saved_name(&cut) { cut } else { String::new() }
}

/// Spaces read back from the preference, keeping only well-formed ones.
pub fn parse_spaces(raw: Option<&str>, limit: usize) -> Vec<Space> {
    let Some(Ok(serde_json::Value::Array(items))) = raw.map(serde_json::from_str::<serde_json::Value>) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let Some(object) = item.as_object() else { continue };
        let text = |key: &str| object.get(key).and_then(|v| v.as_str());
        let (Some(id), Some(name), Some(icon)) = (text("id"), text("name"), text("icon")) else { continue };
        if !is_id(id) || seen.contains(id) || icon.is_empty() || icon.encode_utf16().count() > 64 {
            continue;
        }
        let name = clean_name(name);
        if name.is_empty() {
            continue;
        }
        seen.insert(id.to_owned());
        let mut space = Space::new(id, name, icon);
        space.theme = object.get("theme").and_then(parse_workspace_theme);
        space.saved = text("saved").filter(|s| is_saved_name(s)).map(Into::into);
        space.data = text("data").filter(|d| *d != HOME_DATA && is_space_data(d)).map(Into::into);
        space.deleting = space.data.is_some() && object.get("deleting") == Some(&serde_json::Value::Bool(true));
        space.closed = object.get("closed") == Some(&serde_json::Value::Bool(true));
        out.push(space);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// The open spaces and the closed ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpaceCatalog {
    pub spaces: Vec<Space>,
    pub closed_spaces: Vec<Space>,
}

/// Reads the list, with reversibly closed spaces.
pub fn read_space_catalog(raw: Option<&str>) -> SpaceCatalog {
    let records = parse_spaces(raw, usize::MAX);
    let (closed, open): (Vec<Space>, Vec<Space>) = records.into_iter().partition(|s| s.closed);
    SpaceCatalog {
        spaces: open.into_iter().take(MAX_SPACES).collect(),
        closed_spaces: closed.into_iter().map(|s| Space { closed: false, ..s }).collect(),
    }
}

/// The catalog as saved.
pub fn write_space_catalog(spaces: &[Space], closed: &[Space]) -> String {
    let all: Vec<Space> = spaces.iter().cloned().chain(closed.iter().map(|s| Space { closed: true, ..s.clone() })).collect();
    serde_json::to_string(&all).unwrap_or_else(|_| "[]".into())
}

/// The space a tab shows in: none for a favourite; its own while that
/// exists; else the one showing.
pub fn space_of<'a>(tab: &'a Tab, spaces: &[Space], active: &'a str) -> Option<&'a str> {
    if tab.pinned {
        return None;
    }
    match tab.space.as_deref() {
        Some(space) if spaces.iter().any(|s| s.id == space) => Some(space),
        _ => Some(active),
    }
}

/// The tabs a space shows of its own, in strip order.
pub fn tabs_of(tabs: &[Arc<Tab>], space: &str, spaces: &[Space], active: &str) -> Vec<Arc<Tab>> {
    tabs.iter().filter(|t| space_of(t, spaces, active) == Some(space)).cloned().collect()
}

/// Tabs without a space, or in one that's gone.
pub fn strays(tabs: &[Arc<Tab>], spaces: &[Space]) -> Vec<Arc<Tab>> {
    tabs.iter()
        .filter(|t| !t.pinned && t.space.as_deref().is_none_or(|space| !spaces.iter().any(|s| s.id == space)))
        .cloned()
        .collect()
}

/// The space a window starts in: the active tab's, else the one remembered,
/// else the first.
pub fn starting_space(spaces: &[Space], active_tab: Option<&Tab>, remembered: Option<&str>) -> Option<String> {
    if let Some(tab) = active_tab
        && !tab.pinned
        && let Some(space) = &tab.space
        && spaces.iter().any(|s| &s.id == space)
    {
        return Some(space.clone());
    }
    if let Some(remembered) = remembered
        && spaces.iter().any(|s| s.id == remembered)
    {
        return Some(remembered.to_owned());
    }
    spaces.first().map(|s| s.id.clone())
}

/// The space `step` places from `id`, round the ends when `wrap`.
pub fn neighbour<'a>(spaces: &'a [Space], id: &str, step: isize, wrap: bool) -> Option<&'a Space> {
    let Some(at) = spaces.iter().position(|s| s.id == id) else { return spaces.first() };
    let count = spaces.len() as isize;
    let to = at as isize + step;
    if (0..count).contains(&to) {
        return spaces.get(to as usize);
    }
    if !wrap || count < 2 {
        return None;
    }
    spaces.get(to.rem_euclid(count) as usize)
}

/// `:space go`: a number (from 1) or a name (any case, or its start).
pub fn find_space<'a>(spaces: &'a [Space], query: &str) -> Option<&'a Space> {
    let q = query.trim();
    if !q.is_empty() && q.bytes().all(|b| b.is_ascii_digit()) {
        let n: usize = q.parse().ok()?;
        return n.checked_sub(1).and_then(|i| spaces.get(i));
    }
    let lower = q.to_lowercase();
    spaces
        .iter()
        .find(|s| s.name.to_lowercase() == lower)
        .or_else(|| spaces.iter().find(|s| s.name.to_lowercase().starts_with(&lower)))
}

/// The tab shown on arriving in a space: the one last selected there, else
/// its last tab, else none.
pub fn arrival_tab(tabs: &[Arc<Tab>], space: &str, spaces: &[Space], active: &str, last: Option<&str>) -> Option<Arc<Tab>> {
    let own = tabs_of(tabs, space, spaces, active);
    own.iter().find(|t| Some(t.id.as_str()) == last).or(own.last()).cloned()
}

/// The saved spaces, by saved name.
pub fn saved_spaces(spaces: &[Space]) -> BTreeMap<String, String> {
    spaces.iter().filter_map(|s| s.saved.clone().map(|saved| (saved, s.id.clone()))).collect()
}

/// How far a swipe must go, as a share of the width, to change space.
pub const SWIPE_THRESHOLD: f64 = 0.25;
/// How much of the fingers' speed counts, per point per second.
const SWIPE_VELOCITY_SHARE: f64 = 0.5 / 1000.0;

/// What a two-finger swipe does when let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeOutcome {
    Switch(usize),
    Create,
    Stay,
}

/// Past a quarter of the width (speed helps), the next or previous space;
/// left past the last, a new one; otherwise nothing.
pub fn swipe_outcome(dx: f64, velocity: f64, width: f64, index: usize, count: usize) -> SwipeOutcome {
    if width <= 0.0 {
        return SwipeOutcome::Stay;
    }
    let progress = -dx / width - velocity * SWIPE_VELOCITY_SHARE;
    if progress.abs() < SWIPE_THRESHOLD {
        return SwipeOutcome::Stay;
    }
    if progress > 0.0 {
        let to = index + 1;
        if to >= count {
            return if count < MAX_SPACES { SwipeOutcome::Create } else { SwipeOutcome::Stay };
        }
        SwipeOutcome::Switch(to)
    } else {
        index.checked_sub(1).map_or(SwipeOutcome::Stay, SwipeOutcome::Switch)
    }
}

/// How far the space follows the fingers, resisting past the ends.
pub fn swipe_offset(dx: f64, index: usize, count: usize, width: f64) -> f64 {
    let toward_end = (dx > 0.0 && index == 0) || (dx < 0.0 && index + 1 == count);
    if !toward_end || width <= 0.0 {
        return dx;
    }
    let reach = if dx < 0.0 { width * 0.35 } else { width * 0.12 };
    dx.signum() * reach * (1.0 - 1.0 / (dx.abs() / reach + 1.0))
}

/// Where the fingers are taking the space: the next one, at the edge it
/// comes from, or New Space (`None`) past the last.
#[derive(Clone, Debug, PartialEq)]
pub struct SlideHint {
    /// 1 when it comes from the right.
    pub side: i8,
    pub space: Option<Space>,
}

/// The hint while the fingers are `dx` along over space `index`.
pub fn slide_hint(dx: f64, spaces: &[Space], index: usize) -> Option<SlideHint> {
    if dx == 0.0 {
        return None;
    }
    let side: i8 = if dx < 0.0 { 1 } else { -1 };
    let to = index.checked_add_signed(side as isize).and_then(|to| spaces.get(to));
    match to {
        Some(space) => Some(SlideHint { side, space: Some(space.clone()) }),
        None if side > 0 && spaces.len() < MAX_SPACES => Some(SlideHint { side, space: None }),
        None => None,
    }
}

/// What a let-go swipe does: show a space or make one, and the side it
/// slides in from (1, the right).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlideGo {
    Switch { id: String, direction: i8 },
    Create,
}

impl SlideGo {
    pub fn direction(&self) -> i8 {
        match self {
            Self::Switch { direction, .. } => *direction,
            Self::Create => 1,
        }
    }
}

/// The swipe let go `dx` along at `velocity` over space `index` of an area
/// `width` wide: where it goes, if anywhere.
pub fn swipe_end(dx: f64, velocity: f64, width: f64, spaces: &[Space], index: usize) -> Option<SlideGo> {
    match swipe_outcome(dx, velocity, width, index, spaces.len()) {
        SwipeOutcome::Stay => None,
        SwipeOutcome::Create => Some(SlideGo::Create),
        SwipeOutcome::Switch(to) => {
            Some(SlideGo::Switch { id: spaces.get(to)?.id.clone(), direction: if to > index { 1 } else { -1 } })
        }
    }
}

/// What the window shows of a snapshot with `active` showing: favourites,
/// the space's own tabs, and the active tab (with its split). Groups with
/// nothing left go. The same snapshot comes back when nothing is hidden.
pub fn space_view(snapshot: &Arc<Snapshot>, spaces: &[Space], active: Option<&str>) -> Arc<Snapshot> {
    let Some(active) = active else { return snapshot.clone() };
    if spaces.is_empty() {
        return snapshot.clone();
    }
    let split = snapshot.active_tab().and_then(|t| t.split.as_deref());
    let active_id = snapshot.active_tab_id.as_deref();
    let visible = |t: &Arc<Tab>| {
        t.pinned
            || Some(t.id.as_str()) == active_id
            || (split.is_some() && t.split.as_deref() == split)
            || space_of(t, spaces, active) == Some(active)
    };
    if snapshot.tabs.iter().all(visible) {
        return snapshot.clone();
    }
    let mut view = (**snapshot).clone();
    view.tabs.retain(visible);
    if let Some(groups) = &mut view.groups
        && !groups.is_empty()
    {
        let used: HashSet<&str> = view.tabs.iter().filter_map(|t| t.group.as_deref()).collect();
        groups.retain(|group| used.contains(group.id.as_str()));
    }
    Arc::new(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_hints_at_and_goes_to_the_space_beside() {
        let spaces = vec![Space::new("a", "A", "house"), Space::new("b", "B", "leaf")];
        assert_eq!(slide_hint(-10.0, &spaces, 0).map(|h| (h.side, h.space.map(|s| s.id))), Some((1, Some("b".into()))));
        assert_eq!(slide_hint(10.0, &spaces, 0), None);
        assert_eq!(slide_hint(-10.0, &spaces, 1), Some(SlideHint { side: 1, space: None }));
        assert_eq!(slide_hint(0.0, &spaces, 0), None);
        assert_eq!(swipe_end(-200.0, 0.0, 300.0, &spaces, 0), Some(SlideGo::Switch { id: "b".into(), direction: 1 }));
        assert_eq!(swipe_end(200.0, 0.0, 300.0, &spaces, 1), Some(SlideGo::Switch { id: "a".into(), direction: -1 }));
        assert_eq!(swipe_end(-200.0, 0.0, 300.0, &spaces, 1), Some(SlideGo::Create));
        assert_eq!(swipe_end(-20.0, 0.0, 300.0, &spaces, 0), None);
    }
    use crate::testing::{snapshot_with, tab};
    use merlin_protocol::TabGroup;

    fn sp(id: &str) -> Space {
        Space::new(id, id.to_uppercase(), "house")
    }

    fn with_data(id: &str, data: &str) -> Space {
        Space { data: Some(data.into()), ..sp(id) }
    }

    fn spaces() -> Vec<Space> {
        vec![sp("a"), sp("b"), sp("c")]
    }

    fn in_space(id: &str, space: &str) -> Tab {
        Tab { space: Some(space.into()), ..tab(id) }
    }

    fn ids(tabs: &[Arc<Tab>]) -> Vec<&str> {
        tabs.iter().map(|t| t.id.as_str()).collect()
    }

    #[test]
    fn a_space_shows_the_favourites_its_own_tabs_and_the_active_tab() {
        let tabs = vec![
            Tab { pinned: true, ..tab("fav") },
            in_space("a1", "a"),
            in_space("b1", "b"),
            tab("loose"),
            in_space("gone", "z"),
        ];
        let view = space_view(&snapshot_with(tabs.clone(), Some("a1")), &spaces(), Some("a"));
        assert_eq!(ids(&view.tabs), ["fav", "a1", "loose", "gone"]);
        let view = space_view(&snapshot_with(tabs.clone(), Some("b1")), &spaces(), Some("a"));
        assert_eq!(ids(&view.tabs), ["fav", "a1", "b1", "loose", "gone"]);
        let all = snapshot_with(vec![in_space("a1", "a")], Some("a1"));
        assert!(Arc::ptr_eq(&space_view(&all, &spaces(), Some("a")), &all));
        assert_eq!(space_view(&snapshot_with(tabs.clone(), Some("a1")), &spaces(), None).tabs.len(), tabs.len());
    }

    #[test]
    fn a_split_view_stays_whole_and_groups_with_nothing_showing_go() {
        let tabs = vec![
            Tab { split: Some("s".into()), ..in_space("a1", "a") },
            Tab { split: Some("s".into()), ..in_space("b1", "b") },
            Tab { group: Some("g".into()), ..in_space("b2", "b") },
        ];
        let mut snapshot = (*snapshot_with(tabs, Some("a1"))).clone();
        snapshot.groups = Some(vec![TabGroup {
            id: "g".into(),
            title: String::new(),
            color: merlin_protocol::vocabulary::GroupColor::ALL[0],
            collapsed: false,
        }]);
        let view = space_view(&Arc::new(snapshot), &spaces(), Some("a"));
        assert_eq!(ids(&view.tabs), ["a1", "b1"]);
        assert_eq!(view.groups.as_deref(), Some(&[][..]));
    }

    #[test]
    fn strays_are_the_unpinned_tabs_with_no_space_or_a_space_that_is_gone() {
        let tabs: Vec<Arc<Tab>> = [Tab { pinned: true, ..tab("p") }, in_space("a1", "a"), tab("n"), in_space("z", "z")]
            .into_iter()
            .map(Arc::new)
            .collect();
        assert_eq!(ids(&strays(&tabs, &spaces())), ["n", "z"]);
        assert_eq!(ids(&tabs_of(&tabs, "b", &spaces(), "b")), ["n", "z"]);
    }

    #[test]
    fn arriving_in_a_space_shows_its_last_selected_tab_else_its_last_tab_else_none() {
        let tabs: Vec<Arc<Tab>> =
            [in_space("b1", "b"), in_space("b2", "b"), in_space("a1", "a")].into_iter().map(Arc::new).collect();
        assert_eq!(arrival_tab(&tabs, "b", &spaces(), "a", Some("b1")).unwrap().id, "b1");
        assert_eq!(arrival_tab(&tabs, "b", &spaces(), "a", Some("a1")).unwrap().id, "b2");
        assert!(arrival_tab(&tabs, "c", &spaces(), "a", None).is_none());
    }

    #[test]
    fn a_window_starts_in_its_active_tabs_space_else_the_one_remembered_else_the_first() {
        assert_eq!(starting_space(&spaces(), Some(&in_space("t", "c")), Some("b")).as_deref(), Some("c"));
        let pinned = Tab { pinned: true, ..in_space("t", "c") };
        assert_eq!(starting_space(&spaces(), Some(&pinned), Some("b")).as_deref(), Some("b"));
        assert_eq!(starting_space(&spaces(), None, Some("gone")).as_deref(), Some("a"));
        assert_eq!(starting_space(&[], None, None), None);
    }

    #[test]
    fn stepping_goes_round_the_ends_unless_told_not_to() {
        let s = spaces();
        assert_eq!(neighbour(&s, "c", 1, true).unwrap().id, "a");
        assert_eq!(neighbour(&s, "a", -1, true).unwrap().id, "c");
        assert!(neighbour(&s, "c", 1, false).is_none());
        assert!(neighbour(&[sp("a")], "a", 1, true).is_none());
    }

    #[test]
    fn space_go_takes_a_number_or_a_name() {
        assert_eq!(find_space(&spaces(), "2").unwrap().id, "b");
        assert!(find_space(&spaces(), "9").is_none());
        let named = |id: &str, name: &str| Space { name: name.into(), ..sp(id) };
        assert_eq!(find_space(&[named("w", "Work"), named("x", "Workout")], "work").unwrap().id, "w");
        assert_eq!(find_space(&[named("x", "Workout")], "wo").unwrap().id, "x");
    }

    #[test]
    fn names_are_trimmed_and_one_line_and_new_ones_numbered_past_those_taken() {
        assert_eq!(clean_name("  Deep \n work  "), "Deep work");
        assert_eq!(clean_name(&"x".repeat(80)).chars().count(), 64);
        let named = |id: &str, name: &str| Space { name: name.into(), ..sp(id) };
        assert_eq!(next_name(&[named("a", "Home")]), "Space 2");
        assert_eq!(next_name(&[named("a", "Home"), named("b", "Space 2")]), "Space 3");
        assert_eq!(saved_name_for("My Work ✨"), "My-Work");
        assert_eq!(saved_name_for("✨"), "");
        assert_eq!(saved_name_for("Café"), "Cafe");
    }

    #[test]
    fn spaces_read_back_keep_only_well_formed_ones_once_each() {
        let raw = serde_json::json!([
            { "id": "a", "name": "Home", "icon": "house", "theme": null, "saved": "home" },
            { "id": "a", "name": "Again", "icon": "house" },
            { "id": "bad id", "name": "X", "icon": "house" },
            { "id": "b", "name": "   ", "icon": "house" },
            { "id": "c", "name": "Work", "icon": "briefcase", "saved": "../evil" },
        ])
        .to_string();
        let read = parse_spaces(Some(&raw), MAX_SPACES);
        assert_eq!(read.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!(read[0].saved.as_deref(), Some("home"));
        assert_eq!(read[1].saved, None);
        assert!(parse_spaces(Some("nonsense"), MAX_SPACES).is_empty());
        assert!(parse_spaces(None, MAX_SPACES).is_empty());
        let many: Vec<_> =
            (0..20).map(|i| serde_json::json!({ "id": format!("s{i}"), "name": format!("S{i}"), "icon": "house" })).collect();
        assert_eq!(parse_spaces(Some(&serde_json::Value::from(many).to_string()), MAX_SPACES).len(), MAX_SPACES);
        assert_eq!(saved_spaces(&read), BTreeMap::from([("home".to_owned(), "a".to_owned())]));
    }

    #[test]
    fn a_swipe_past_a_quarter_of_the_width_changes_space_and_past_the_last_makes_one() {
        assert_eq!(swipe_outcome(-30.0, 0.0, 200.0, 0, 3), SwipeOutcome::Stay);
        assert_eq!(swipe_outcome(-60.0, 0.0, 200.0, 0, 3), SwipeOutcome::Switch(1));
        assert_eq!(swipe_outcome(60.0, 0.0, 200.0, 1, 3), SwipeOutcome::Switch(0));
        assert_eq!(swipe_outcome(60.0, 0.0, 200.0, 0, 3), SwipeOutcome::Stay);
        assert_eq!(swipe_outcome(-60.0, 0.0, 200.0, 2, 3), SwipeOutcome::Create);
        assert_eq!(swipe_outcome(-60.0, 0.0, 200.0, MAX_SPACES - 1, MAX_SPACES), SwipeOutcome::Stay);
        assert_eq!(swipe_outcome(-20.0, -400.0, 200.0, 0, 3), SwipeOutcome::Switch(1));
        assert_eq!(swipe_outcome(-60.0, 0.0, 0.0, 0, 3), SwipeOutcome::Stay);
    }

    #[test]
    fn a_swipe_follows_the_fingers_resisting_past_the_ends() {
        assert_eq!(swipe_offset(-50.0, 1, 3, 200.0), -50.0);
        let pulled = swipe_offset(100.0, 0, 3, 200.0);
        assert!(pulled > 0.0 && pulled < 200.0 * 0.12);
        assert!(swipe_offset(-100.0, 2, 3, 200.0).abs() < 200.0 * 0.35);
    }

    #[test]
    fn a_window_places_tabs_only_in_the_spaces_with_its_data() {
        let all = vec![sp("home"), with_data("work", "Profile 1"), sp("study"), with_data("side", "Profile 1")];
        let names = |s: Cow<'_, [Space]>| s.into_owned().into_iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(names(own_spaces(&all, Some("Default"))), ["home", "study"]);
        assert_eq!(names(own_spaces(&all, Some("Profile 1"))), ["work", "side"]);
        assert_eq!(own_spaces(&all, None).len(), 4);
        assert!(matches!(own_spaces(&all, None), Cow::Borrowed(_)));
        assert!(matches!(own_spaces(&all[..1], Some("Default")), Cow::Borrowed(_)));
        assert_eq!(data_of(&all[0]), "Default");
        let tabs: Vec<Arc<Tab>> = [in_space("w1", "work"), in_space("h1", "home")].into_iter().map(Arc::new).collect();
        assert_eq!(ids(&strays(&tabs, &own_spaces(&all, Some("Default")))), ["w1"]);
    }

    #[test]
    fn deleting_the_last_space_with_some_data_deletes_the_data_never_homes() {
        let all = vec![
            sp("home"),
            sp("study"),
            with_data("work", "Profile 1"),
            with_data("side", "Profile 1"),
            with_data("solo", "Profile 2"),
        ];
        assert!(data_left_unused(&all, "solo"));
        assert!(!data_left_unused(&all, "work"));
        let without_side: Vec<Space> = all.iter().filter(|s| s.id != "side").cloned().collect();
        assert!(data_left_unused(&without_side, "work"));
        assert!(!data_left_unused(&[sp("home"), with_data("x", "Profile 1")], "home"));
        assert_eq!(sharing_with(&all, "work"), ["SIDE"]);
        assert_eq!(sharing_with(&all, "home"), ["STUDY"]);
        assert!(sharing_with(&all, "solo").is_empty());
    }

    #[test]
    fn names_read_as_a_sentence() {
        let list = |names: &[&str]| list_names(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!(list(&[]), "");
        assert_eq!(list(&["Home"]), "Home");
        assert_eq!(list(&["Home", "Work"]), "Home and Work");
        assert_eq!(list(&["Home", "Work", "Study"]), "Home, Work and Study");
    }

    #[test]
    fn a_space_keeps_its_data_across_a_restart_and_only_well_formed_data() {
        let raw = serde_json::json!([
            { "id": "a", "name": "A", "icon": "house", "theme": null, "data": "Profile 3" },
            { "id": "b", "name": "B", "icon": "house", "theme": null, "data": "Default" },
            { "id": "c", "name": "C", "icon": "house", "theme": null, "data": "../Default" },
            { "id": "d", "name": "D", "icon": "house", "theme": null, "data": "Profile 01" },
        ])
        .to_string();
        let data: Vec<Option<String>> = parse_spaces(Some(&raw), MAX_SPACES).into_iter().map(|s| s.data).collect();
        assert_eq!(data, [Some("Profile 3".into()), None, None, None]);
    }

    #[test]
    fn closed_spaces_retain_ownership_across_restarts_and_pending_deletions_remain_retryable() {
        let shared = with_data("work", "Profile 1");
        let closed = with_data("side", "Profile 1");
        let deleting = Space { deleting: true, ..with_data("gone", "Profile 2") };
        let old = read_space_catalog(Some(&serde_json::to_string(std::slice::from_ref(&shared)).unwrap()));
        assert_eq!(old, SpaceCatalog { spaces: vec![shared.clone()], closed_spaces: vec![] });
        let next =
            read_space_catalog(Some(&write_space_catalog(&[shared.clone(), deleting.clone()], std::slice::from_ref(&closed))));
        assert_eq!(next, SpaceCatalog { spaces: vec![shared.clone(), deleting], closed_spaces: vec![closed] });
        let all: Vec<Space> = next.spaces.iter().chain(&next.closed_spaces).cloned().collect();
        assert!(!data_left_unused(&all, &shared.id));
    }
}
