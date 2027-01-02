//! A window's spaces at work (`state/spaceManager.ts`), as Zen's space
//! manager runs them: which space shows, switching between them, new tabs
//! joining the one showing, and the `:space` commands. The rules are in
//! [`crate::spaces`].
//!
//! A window holds one data's tabs (`Snapshot::data`): it shows and places
//! tabs in its own data's spaces, and going to a space with other data asks
//! Chromium to show the window that holds it (`spaces.showData`), whose own
//! manager then shows the space.
//!
//! The manager is plain state: each step reads the window's facts and
//! returns what to do, which the shell carries out. Saving the spaces is
//! synchronous there, so React's guards against making the first space
//! twice while a save was in flight aren't needed.

use std::collections::{BTreeMap, HashMap, HashSet};

use merlin_protocol::{Call, Request, Snapshot, WindowKind};

use crate::spaces::{
    HOME_DATA, MAX_SPACES, SPACE_ICONS, Space, arrival_tab, clean_name, data_left_unused, data_of, find_space, first_space,
    neighbour, new_space_id, next_name, own_spaces, saved_spaces, starting_space, strays,
};
use crate::workspace_theme::WorkspaceTheme;

/// How long a switch waits for Chromium to show the space's tab before the
/// active tab's space counts again.
const ARRIVAL_MS: u64 = 1500;
/// How long tabs of a saved space being opened wait for their space to be
/// saved before they count as strays.
const INCOMING_MS: u64 = 10_000;

/// What the window knows when the manager takes a step.
#[derive(Clone, Copy, Debug)]
pub struct SpaceFacts<'a> {
    /// Chromium's snapshot, before the space view.
    pub snapshot: Option<&'a Snapshot>,
    pub spaces: &'a [Space],
    pub closed: &'a [Space],
    /// The spaces have been read from the preferences.
    pub loaded: bool,
    /// The space showing.
    pub active: Option<&'a str>,
    /// The tab last selected in each space.
    pub last_selected: &'a BTreeMap<String, String>,
    /// Data being deleted, in any window.
    pub deleting_data: &'a HashSet<String>,
    /// Milliseconds on any steady clock.
    pub now: u64,
}

impl SpaceFacts<'_> {
    /// Spaces are for normal windows that keep a session: not private
    /// windows (as in Zen) or pop-ups.
    fn enabled(&self) -> bool {
        self.snapshot.is_some_and(|s| !s.private && s.kind != Some(WindowKind::Popup))
    }

    fn data(&self) -> Option<&str> {
        self.snapshot.and_then(|s| s.data.as_deref()).filter(|d| !d.is_empty())
    }

    /// The spaces this window has tabs in: those with its data.
    fn mine(&self) -> std::borrow::Cow<'_, [Space]> {
        own_spaces(self.spaces, self.data())
    }
}

/// One thing for the shell to do.
#[derive(Clone, Debug, PartialEq)]
pub enum SpaceEffect {
    /// Save the open spaces, and the closed ones when given.
    Save { spaces: Vec<Space>, closed: Option<Vec<Space>> },
    /// Tell Chromium.
    Call(Call),
    /// Ask Chromium, saying if it fails.
    Ask(Request),
    /// Show space `id`, sliding in from `direction` (1: the right) when
    /// given; then take another step.
    Show { id: String, direction: Option<i8> },
    /// Make `id` the space showing, without a slide.
    SetActive(Option<String>),
    /// Remember the tab last selected in a space.
    Remember { space: String, tab: String },
    /// Say what went wrong.
    Fail(String),
    /// Delete space `space` with its data, which no other space uses: mark
    /// it deleting, have Chromium delete the data, then forget the space.
    DeleteData { space: String, data: String },
}

/// A window's space manager.
#[derive(Clone, Debug, Default)]
pub struct SpaceManager {
    /// While a switch waits for its tab to show, the old active tab doesn't
    /// pull the window back.
    arriving: Option<(String, u64)>,
    /// Tabs Chromium is being told to put in a space, and which: until a
    /// snapshot shows them there, their old space doesn't count.
    placing: HashMap<String, String>,
    /// Previous strip order. No need to rebuild a set on every page update.
    seen: Option<Vec<String>>,
    /// Spaces a saved space is opening into, until the window shows them
    /// (by when to give up).
    incoming: HashMap<String, u64>,
    /// A new tab that joined the space showing though Chromium had put it in
    /// this other one, and until when that one may still be asked for.
    filed: Option<(String, String, u64)>,
    /// Spaces another browser's tabs are arriving in: they stay there.
    filling: HashSet<String>,
    /// What Chromium was last told.
    told: Option<Activation>,
}

#[derive(Clone, Debug)]
struct Activation {
    id: String,
    saved: String,
    others: BTreeMap<String, String>,
}

/// An icon no other space uses yet, so new spaces are told apart.
pub(crate) fn fresh_icon(spaces: &[Space]) -> String {
    // Use the illustrated set first. Never rewrite a saved choice.
    ["house", "leaf", "sun.max"]
        .into_iter()
        .chain(SPACE_ICONS.iter().copied())
        .find(|icon| !spaces.iter().any(|s| s.icon == *icon))
        .unwrap_or("circle.fill")
        .to_owned()
}

/// A space's data as a field: none for Home's.
fn own_data(data: Option<&str>) -> Option<String> {
    data.filter(|d| *d != HOME_DATA).map(str::to_owned)
}

impl SpaceManager {
    /// Chromium is told which space shows, for `:space save` and open,
    /// autosave, gt and new tabs; only when something changed.
    fn tell(&mut self, facts: &SpaceFacts<'_>, id: &str, out: &mut Vec<SpaceEffect>) {
        let saved = facts.spaces.iter().find(|s| s.id == id).and_then(|s| s.saved.as_deref()).unwrap_or_default();
        let others = saved_spaces(facts.spaces);
        if self.told.as_ref().is_some_and(|last| last.id == id && last.saved == saved && last.others == others) {
            return;
        }
        self.told = Some(Activation { id: id.into(), saved: saved.into(), others: others.clone() });
        out.push(SpaceEffect::Call(Call::SpacesActivate { space_id: id.into(), saved: saved.into(), saved_spaces: others }));
    }

    /// Chromium refused what it was told: tell it again next time.
    pub fn forget_told(&mut self) {
        self.told = None;
    }

    fn place(&mut self, tab_id: &str, space: &str, out: &mut Vec<SpaceEffect>) {
        if self.placing.get(tab_id).is_some_and(|s| s == space) {
            return;
        }
        self.placing.insert(tab_id.to_owned(), space.to_owned());
        out.push(SpaceEffect::Call(Call::TabsSetSpace { tab_id: tab_id.to_owned(), space: space.to_owned() }));
    }

    /// Keep IDs for the common ends of the strip. Only the changed range
    /// can contain a newly opened, reordered or closed tab.
    fn new_tabs<'a>(&mut self, snapshot: &'a Snapshot) -> Vec<&'a merlin_protocol::Tab> {
        let tabs = &snapshot.tabs;
        let Some(seen) = &mut self.seen else {
            self.seen = Some(tabs.iter().map(|tab| tab.id.clone()).collect());
            return Vec::new();
        };
        let prefix = seen.iter().zip(tabs).take_while(|(id, tab)| **id == tab.id).count();
        if prefix == seen.len() && prefix == tabs.len() {
            return Vec::new();
        }
        let suffix = seen[prefix..].iter().rev().zip(tabs[prefix..].iter().rev()).take_while(|(id, tab)| **id == tab.id).count();
        let mut removed: HashSet<_> = seen.drain(prefix..seen.len() - suffix).collect();
        let mut fresh = Vec::new();
        seen.splice(
            prefix..prefix,
            tabs[prefix..tabs.len() - suffix].iter().map(|tab| {
                removed.take(&tab.id).unwrap_or_else(|| {
                    fresh.push(tab.as_ref());
                    tab.id.clone()
                })
            }),
        );
        for id in removed {
            self.placing.remove(&id);
        }
        fresh
    }

    /// Brings the window in line with Chromium's tabs and the spaces: run on
    /// every snapshot and change of spaces.
    pub fn sync(&mut self, facts: &SpaceFacts<'_>) -> Vec<SpaceEffect> {
        let mut out = Vec::new();
        let Some(snapshot) = facts.snapshot else { return out };
        let fresh = self.new_tabs(snapshot);
        if !self.placing.is_empty() {
            for tab in &snapshot.tabs {
                if let Some(space) = &tab.space
                    && self.placing.get(&tab.id) == Some(space)
                {
                    self.placing.remove(&tab.id);
                }
            }
        }
        if !facts.loaded {
            return out;
        }
        if !facts.enabled() {
            if facts.active.is_some() {
                out.push(SpaceEffect::SetActive(None));
            }
            return out;
        }
        let every = facts.spaces;
        let now = facts.now;
        self.incoming.retain(|id, until| now <= *until && facts.active != Some(id.as_str()));
        if every.is_empty() {
            // The first window to look makes the first space; every tab joins it.
            out.push(SpaceEffect::Save { spaces: vec![first_space(None)], closed: None });
            return out;
        }
        // Tabs are placed only in the spaces with this window's data.
        let all = facts.mine();
        if all.iter().any(|s| s.deleting) {
            return out;
        }
        if all.is_empty() {
            // Data no space has any more (its spaces deleted while it was
            // closed): a space of its own takes its tabs.
            let data = facts.data().unwrap_or(HOME_DATA);
            if facts.closed.iter().any(|s| data_of(s) == data) || every.len() >= MAX_SPACES || facts.deleting_data.contains(data)
            {
                return out;
            }
            let mut space = Space::new(new_space_id(), next_name(every), fresh_icon(every));
            space.data = own_data(Some(data));
            let mut next = every.to_vec();
            next.push(space);
            out.push(SpaceEffect::Save { spaces: next, closed: None });
            return out;
        }
        let active_tab = snapshot.active_tab_id.as_deref().and_then(|id| snapshot.tabs.iter().find(|t| t.id == id));
        let initial;
        let active = match facts.active.filter(|a| all.iter().any(|s| s.id == *a)) {
            Some(active) => active,
            None => {
                let Some(start) = starting_space(&all, active_tab.map(|t| &**t), None) else { return out };
                out.push(SpaceEffect::SetActive(Some(start.clone())));
                initial = start;
                initial.as_str()
            }
        };
        // A new tab joins the space showing (or being arrived in), as a new
        // tab does in Zen. Chromium files it with the tab that opened it,
        // which for New Tab is whichever tab was active.
        if !fresh.is_empty() {
            let target = self.arriving.as_ref().map_or_else(|| active.to_owned(), |(space, _)| space.clone());
            for tab in fresh {
                let Some(space) = &tab.space else { continue };
                if tab.pinned
                    || *space == target
                    || self.incoming.contains_key(space)
                    || self.filling.contains(space)
                    || !all.iter().any(|s| &s.id == space)
                {
                    continue;
                }
                self.filed = Some((tab.id.clone(), space.clone(), now + INCOMING_MS));
                self.place(&tab.id, &target, &mut out);
            }
        }
        let active_space = active_tab.and_then(|t| self.placing.get(&t.id).or(t.space.as_ref()));
        if let Some((space, until)) = &self.arriving
            && (now > *until || active_tab.is_none_or(|t| t.pinned || active_space == Some(space)))
        {
            self.arriving = None;
        }
        // A tab chosen in another space (gt, Ctrl-Tab, a link, the palette)
        // shows that space, as in Zen.
        if self.arriving.is_none()
            && let Some(tab) = active_tab
            && !tab.pinned
            && let Some(space) = active_space
            && space != active
            && all.iter().any(|s| &s.id == space)
        {
            out.push(SpaceEffect::Show { id: space.clone(), direction: None });
            return out;
        }
        if let Some(tab) = active_tab
            && !tab.pinned
            && active_space.is_none_or(|space| space == active)
            && facts.last_selected.get(active) != Some(&tab.id)
        {
            out.push(SpaceEffect::Remember { space: active.to_owned(), tab: tab.id.clone() });
        }
        // Not while a saved space is opening: Chromium has already switched
        // to it, and the space showing here is about to change too.
        if self.incoming.is_empty() {
            self.tell(facts, active, &mut out);
        }
        // Tabs with no space yet, or whose space is gone, join the one
        // showing; not those of a saved space being opened.
        for tab in strays(&snapshot.tabs, &all) {
            let waiting = tab
                .space
                .as_ref()
                .is_some_and(|space| self.incoming.contains_key(space) || facts.closed.iter().any(|s| &s.id == space));
            if self.placing.contains_key(&tab.id) || waiting {
                continue;
            }
            self.place(&tab.id, active, &mut out);
        }
        out
    }

    /// Shows a space: its last selected tab, else its last tab, else a new
    /// tab in it (a favourite showing stays).
    pub fn switch_to(&mut self, facts: &SpaceFacts<'_>, id: &str, direction: Option<i8>) -> Vec<SpaceEffect> {
        let Some(snapshot) = facts.snapshot else { return vec![] };
        let Some(space) = facts.spaces.iter().find(|s| s.id == id).filter(|s| !s.deleting) else { return vec![] };
        if facts.active == Some(id) {
            return vec![];
        }
        let all = facts.mine();
        if !all.iter().any(|s| s.id == id) {
            // Another data's space: the window holding that data takes this
            // one's place and shows it.
            return vec![SpaceEffect::Ask(Request::SpacesShowData { space_id: id.to_owned(), data: data_of(space).to_owned() })];
        }
        let active_tab = snapshot.active_tab_id.as_deref().and_then(|a| snapshot.tabs.iter().find(|t| t.id == a));
        let from = facts.active.unwrap_or(id);
        let target = arrival_tab(&snapshot.tabs, id, &all, from, facts.last_selected.get(id).map(String::as_str));
        self.arriving = Some((id.to_owned(), facts.now + ARRIVAL_MS));
        let mut out = vec![SpaceEffect::Show { id: id.to_owned(), direction }];
        match target {
            Some(tab) if snapshot.active_tab_id.as_deref() != Some(tab.id.as_str()) => {
                out.push(SpaceEffect::Call(Call::TabsActivate { tab_id: tab.id.clone() }));
            }
            Some(_) => {}
            None if !active_tab.is_some_and(|t| t.pinned) => {
                out.push(SpaceEffect::Call(Call::TabsCreate { url: None, opener: None, peek: None, background: None }));
            }
            None => {}
        }
        out
    }

    /// The next (1) or previous (-1) space, round the ends as in Zen.
    pub fn step(&mut self, facts: &SpaceFacts<'_>, step: i8) -> Vec<SpaceEffect> {
        let Some(active) = facts.active else { return vec![] };
        let Some(to) = neighbour(facts.spaces, active, isize::from(step), true).map(|s| s.id.clone()) else { return vec![] };
        self.switch_to(facts, &to, Some(step))
    }

    /// Makes a space after the others and shows it, as Arc's New Space does:
    /// in `theme`, with `data` of its own when given (made beforehand),
    /// else the window's.
    pub fn create(
        &mut self,
        facts: &SpaceFacts<'_>,
        name: Option<&str>,
        theme: Option<WorkspaceTheme>,
        data: Option<String>,
    ) -> Vec<SpaceEffect> {
        let all = facts.spaces;
        if !facts.enabled() || all.iter().any(|s| s.deleting && Some(data_of(s)) == Some(facts.data().unwrap_or(HOME_DATA))) {
            return vec![];
        }
        if all.len() >= MAX_SPACES {
            return vec![SpaceEffect::Fail(format!("Merlin keeps at most {MAX_SPACES} spaces"))];
        }
        let named = Some(clean_name(name.unwrap_or_default())).filter(|n| !n.is_empty()).unwrap_or_else(|| next_name(all));
        let mut space = Space::new(new_space_id(), named, fresh_icon(all));
        space.data = own_data(data.as_deref().or(facts.data()));
        space.theme = theme;
        let id = space.id.clone();
        let mut next = all.to_vec();
        next.push(space);
        let mut out = vec![SpaceEffect::Save { spaces: next.clone(), closed: None }];
        let after = SpaceFacts { spaces: &next, ..*facts };
        out.extend(self.switch_to(&after, &id, Some(1)));
        out
    }

    /// Adds spaces brought from another browser after the others, or in place
    /// of the ones there (`instead`: Merlin's first space, not used yet). Tabs
    /// arriving in them stay in them until [`Self::brought`].
    pub fn bring(&mut self, facts: &SpaceFacts<'_>, spaces: &[Space], instead: bool) -> Vec<SpaceEffect> {
        if !facts.enabled() || spaces.is_empty() {
            return vec![];
        }
        let mut next = if instead { Vec::new() } else { facts.spaces.to_vec() };
        if next.len() + spaces.len() > MAX_SPACES {
            return vec![SpaceEffect::Fail(format!("Merlin keeps at most {MAX_SPACES} spaces"))];
        }
        self.filling = spaces.iter().map(|space| space.id.clone()).collect();
        next.extend(spaces.iter().map(|space| Space { data: own_data(facts.data()), ..space.clone() }));
        vec![SpaceEffect::Save { spaces: next, closed: None }]
    }

    /// Their tabs are all here: shows the first of them.
    pub fn brought(&mut self, facts: &SpaceFacts<'_>, first: &str) -> Vec<SpaceEffect> {
        self.filling.clear();
        self.switch_to(facts, first, None)
    }

    /// Close puts the space aside with its identity intact; its own tabs close.
    pub fn close(&mut self, facts: &SpaceFacts<'_>, id: &str) -> Vec<SpaceEffect> {
        self.remove(facts, id, false, None)
    }

    /// Delete forgets the space, and deletes its data when no other space
    /// uses it; the menu asked first, about `confirmed_data`.
    pub fn delete(&mut self, facts: &SpaceFacts<'_>, id: &str, confirmed_data: Option<&str>) -> Vec<SpaceEffect> {
        self.remove(facts, id, true, confirmed_data)
    }

    fn remove(&mut self, facts: &SpaceFacts<'_>, id: &str, permanent: bool, confirmed_data: Option<&str>) -> Vec<SpaceEffect> {
        let all = facts.spaces;
        let Some(gone) = all.iter().find(|s| s.id == id) else { return vec![] };
        if !facts.enabled() || (gone.deleting && !permanent) {
            return vec![];
        }
        if !all.iter().any(|s| !s.deleting && s.id != id) {
            return vec![SpaceEffect::Fail("Merlin keeps at least one space".into())];
        }
        let data = data_of(gone);
        if facts.deleting_data.contains(data) {
            return vec![];
        }
        let catalog: Vec<Space> = all.iter().chain(facts.closed).cloned().collect();
        let wipe = permanent && data_left_unused(&catalog, id);
        if wipe && confirmed_data != Some(data) {
            return vec![SpaceEffect::Fail("The space’s data changed. Choose Delete Space again.".into())];
        }
        let own = facts.mine().iter().any(|s| s.id == id);
        let doomed: Vec<String> = match facts.snapshot {
            Some(snapshot) if own => {
                snapshot.tabs.iter().filter(|t| !t.pinned && t.space.as_deref() == Some(id)).map(|t| t.id.clone()).collect()
            }
            _ => Vec::new(),
        };
        let mut out = Vec::new();
        if facts.active == Some(id) {
            // Any space will do, one with other data too: the window holding
            // its data then takes this one's place.
            let selectable: Vec<Space> = all.iter().filter(|s| !s.deleting || s.id == id).cloned().collect();
            let to = neighbour(&selectable, id, -1, false).or_else(|| neighbour(&selectable, id, 1, false)).map(|s| s.id.clone());
            let Some(to) = to else { return out };
            let switched = self.switch_to(facts, &to, None);
            if switched.is_empty() {
                return out;
            }
            out.extend(switched);
        }
        if wipe {
            // Deleting the data closes its tabs with it.
            out.push(SpaceEffect::DeleteData { space: id.to_owned(), data: data.to_owned() });
            return out;
        }
        let remaining: Vec<Space> = all.iter().filter(|s| s.id != id).cloned().collect();
        let closed = (!permanent).then(|| {
            let mut closed = facts.closed.to_vec();
            closed.push(gone.clone());
            closed
        });
        out.push(SpaceEffect::Save { spaces: remaining, closed });
        out.extend(doomed.into_iter().map(|tab_id| SpaceEffect::Call(Call::TabsClose { tab_id })));
        out
    }

    /// Opens a closed space again and shows it.
    pub fn reopen(&mut self, facts: &SpaceFacts<'_>, id: &str) -> Vec<SpaceEffect> {
        let Some(space) = facts.closed.iter().find(|s| s.id == id) else { return vec![] };
        if !facts.enabled() {
            return vec![];
        }
        if facts.spaces.len() >= MAX_SPACES {
            return vec![SpaceEffect::Fail(format!("Merlin keeps at most {MAX_SPACES} open spaces"))];
        }
        let mut spaces = facts.spaces.to_vec();
        spaces.push(space.clone());
        let closed: Vec<Space> = facts.closed.iter().filter(|s| s.id != id).cloned().collect();
        let mut out = vec![SpaceEffect::Save { spaces: spaces.clone(), closed: Some(closed.clone()) }];
        let after = SpaceFacts { spaces: &spaces, closed: &closed, ..*facts };
        out.extend(self.switch_to(&after, id, None));
        out
    }

    /// Renames a space; an empty name changes nothing.
    pub fn rename(&self, facts: &SpaceFacts<'_>, id: &str, name: &str) -> Vec<SpaceEffect> {
        let clean = clean_name(name);
        if clean.is_empty() {
            return vec![];
        }
        self.update(facts, id, |space| space.name = clean)
    }

    /// Changes one space (its icon, its colour).
    pub fn update(&self, facts: &SpaceFacts<'_>, id: &str, change: impl FnOnce(&mut Space)) -> Vec<SpaceEffect> {
        let mut spaces = facts.spaces.to_vec();
        let Some(space) = spaces.iter_mut().find(|s| s.id == id) else { return vec![] };
        change(space);
        vec![SpaceEffect::Save { spaces, closed: None }]
    }

    /// Moves a space to `index` in the switcher.
    pub fn move_space(&self, facts: &SpaceFacts<'_>, id: &str, index: usize) -> Vec<SpaceEffect> {
        let Some(space) = facts.spaces.iter().find(|s| s.id == id).cloned() else { return vec![] };
        let mut rest: Vec<Space> = facts.spaces.iter().filter(|s| s.id != id).cloned().collect();
        rest.insert(index.min(rest.len()), space);
        vec![SpaceEffect::Save { spaces: rest, closed: None }]
    }

    /// Puts a tab in another space; the window goes with it when it is the
    /// tab showing. A space with other data opens the page again there.
    pub fn move_tab(&self, facts: &SpaceFacts<'_>, tab_id: &str, id: &str) -> Vec<SpaceEffect> {
        let Some(target) = facts.spaces.iter().find(|s| s.id == id) else { return vec![] };
        if !facts.mine().iter().any(|s| s.id == id) {
            return vec![SpaceEffect::Ask(Request::SpacesMoveTabToData {
                tab_id: tab_id.to_owned(),
                space_id: id.to_owned(),
                data: data_of(target).to_owned(),
            })];
        }
        vec![SpaceEffect::Call(Call::TabsSetSpace { tab_id: tab_id.to_owned(), space: id.to_owned() })]
    }

    /// `:space` commands typed in the command line or sent by browserctl.
    pub fn command(&mut self, facts: &SpaceFacts<'_>, verb: &str, arg: &str, space_id: &str) -> Vec<SpaceEffect> {
        if !facts.enabled() {
            return vec![SpaceEffect::Fail("This window has no spaces".into())];
        }
        let all = facts.spaces;
        match verb {
            "next" => self.step(facts, 1),
            "prev" => self.step(facts, -1),
            "go" => {
                if let Some(to) = find_space(all, arg).map(|s| s.id.clone()) {
                    return self.switch_to(facts, &to, None);
                }
                match facts.closed.iter().find(|s| s.name.eq_ignore_ascii_case(arg)).map(|s| s.id.clone()) {
                    Some(archived) => self.reopen(facts, &archived),
                    None => vec![SpaceEffect::Fail(format!("No space {arg}"))],
                }
            }
            "new" => self.create(facts, Some(arg), None, None),
            "rename" => facts.active.map(|active| self.rename(facts, active, arg)).unwrap_or_default(),
            "close" => facts.active.map(|active| self.close(facts, active)).unwrap_or_default(),
            "switch" => match self.filed.take() {
                // A link opened in this space by a rule: its tab came first and
                // joined the space that showed. It goes where it was put.
                Some((tab, space, until))
                    if space == space_id
                        && facts.now <= until
                        && facts.active != Some(space_id)
                        && facts.mine().iter().any(|s| s.id == space)
                        && facts.snapshot.is_some_and(|s| s.active_tab_id.as_deref() == Some(tab.as_str())) =>
                {
                    self.arriving = Some((space.clone(), facts.now + ARRIVAL_MS));
                    let mut out = vec![SpaceEffect::Show { id: space.clone(), direction: None }];
                    self.place(&tab, &space, &mut out);
                    out
                }
                _ => self.switch_to(facts, space_id, None),
            },
            "opened" => {
                // A saved space opened here: the space kept under that name
                // takes its tabs (they join the space showing), else it
                // becomes a space. Its tabs came into this window, so with
                // this window's data.
                let own = facts.mine();
                let known =
                    own.iter().find(|s| s.saved.as_deref() == Some(arg)).or_else(|| own.iter().find(|s| s.id == space_id));
                let arriving = known.map_or(space_id, |s| s.id.as_str()).to_owned();
                self.arriving = Some((arriving, facts.now + ARRIVAL_MS));
                if let Some(known) = known {
                    return vec![SpaceEffect::Show { id: known.id.clone(), direction: None }];
                }
                if all.len() >= MAX_SPACES {
                    return vec![SpaceEffect::Fail(format!("Merlin keeps at most {MAX_SPACES} spaces"))];
                }
                let name = Some(clean_name(arg)).filter(|n| !n.is_empty()).unwrap_or_else(|| next_name(all));
                let mut space = Space::new(space_id, name, fresh_icon(all));
                space.saved = Some(arg.to_owned());
                space.data = own_data(facts.data());
                self.incoming.insert(space_id.to_owned(), facts.now + INCOMING_MS);
                let mut spaces: Vec<Space> = all
                    .iter()
                    .map(|s| if s.saved.as_deref() == Some(arg) { Space { saved: None, ..s.clone() } } else { s.clone() })
                    .collect();
                spaces.push(space);
                vec![SpaceEffect::Save { spaces, closed: None }, SpaceEffect::Show { id: space_id.to_owned(), direction: None }]
            }
            "saved" => {
                // One space per saved name.
                if !all.iter().any(|s| s.id == space_id && s.saved.as_deref() != Some(arg)) {
                    return vec![];
                }
                let spaces = all
                    .iter()
                    .map(|s| {
                        if s.id == space_id {
                            Space { saved: Some(arg.to_owned()), ..s.clone() }
                        } else if s.saved.as_deref() == Some(arg) {
                            Space { saved: None, ..s.clone() }
                        } else {
                            s.clone()
                        }
                    })
                    .collect();
                vec![SpaceEffect::Save { spaces, closed: None }]
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use merlin_protocol::Tab;

    use super::*;
    use crate::testing;

    fn tab(id: &str, space: Option<&str>) -> Arc<Tab> {
        let mut tab = testing::tab(id);
        tab.space = space.map(str::to_owned);
        Arc::new(tab)
    }

    fn snapshot(tabs: Vec<Arc<Tab>>, active: &str) -> Snapshot {
        let mut snapshot = testing::snapshot_value();
        snapshot.tabs = tabs;
        snapshot.active_tab_id = Some(active.into());
        snapshot
    }

    fn spaces() -> Vec<Space> {
        vec![Space::new("home", "Home", "house"), Space::new("work", "Work", "briefcase")]
    }

    fn facts<'a>(
        snapshot: &'a Snapshot,
        spaces: &'a [Space],
        active: Option<&'a str>,
        last: &'a BTreeMap<String, String>,
    ) -> SpaceFacts<'a> {
        static NONE: std::sync::LazyLock<HashSet<String>> = std::sync::LazyLock::new(HashSet::new);
        SpaceFacts {
            snapshot: Some(snapshot),
            spaces,
            closed: &[],
            loaded: true,
            active,
            last_selected: last,
            deleting_data: &NONE,
            now: 1000,
        }
    }

    fn calls(effects: &[SpaceEffect]) -> Vec<String> {
        effects
            .iter()
            .filter_map(|e| match e {
                SpaceEffect::Call(call) => Some(match call {
                    Call::TabsSetSpace { tab_id, space } => format!("place {tab_id} {space}"),
                    Call::SpacesActivate { space_id, .. } => format!("activate {space_id}"),
                    Call::TabsActivate { tab_id } => format!("show {tab_id}"),
                    Call::TabsCreate { .. } => "new tab".into(),
                    Call::TabsClose { tab_id } => format!("close {tab_id}"),
                    other => format!("{other:?}"),
                }),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_first_window_makes_the_first_space() {
        let snap = snapshot(vec![tab("1", None)], "1");
        let last = BTreeMap::new();
        let effects = SpaceManager::default().sync(&facts(&snap, &[], None, &last));
        assert!(matches!(&effects[..], [SpaceEffect::Save { spaces, .. }] if spaces.len() == 1 && spaces[0].name == "Home"));
    }

    #[test]
    fn strays_join_the_space_showing_and_chromium_hears_which_shows_once() {
        let snap = snapshot(vec![tab("1", Some("home")), tab("2", None), tab("3", Some("gone"))], "1");
        let (all, last) = (spaces(), BTreeMap::new());
        let mut manager = SpaceManager::default();
        let effects = manager.sync(&facts(&snap, &all, None, &last));
        assert!(effects.contains(&SpaceEffect::SetActive(Some("home".into()))));
        assert_eq!(calls(&effects), ["activate home", "place 2 home", "place 3 home"]);
        // Asked again before a snapshot shows them placed: nothing more.
        assert!(calls(&manager.sync(&facts(&snap, &all, Some("home"), &last))).is_empty());
    }

    #[test]
    fn a_new_tab_joins_the_space_showing_but_favourites_stay_everywhere() {
        let (all, last) = (spaces(), BTreeMap::new());
        let mut manager = SpaceManager::default();
        let first = snapshot(vec![tab("1", Some("work"))], "1");
        manager.sync(&facts(&first, &all, Some("work"), &last));
        let mut pinned = (*tab("3", Some("home"))).clone();
        pinned.pinned = true;
        let next = snapshot(vec![tab("1", Some("work")), tab("2", Some("home")), Arc::new(pinned)], "1");
        assert_eq!(calls(&manager.sync(&facts(&next, &all, Some("work"), &last))), ["place 2 work"]);
    }

    #[test]
    fn a_link_opened_in_a_space_by_a_rule_stays_there() {
        let (all, last) = (spaces(), BTreeMap::new());
        let mut manager = SpaceManager::default();
        let first = snapshot(vec![tab("1", Some("home"))], "1");
        manager.sync(&facts(&first, &all, Some("home"), &last));
        // Chromium opens it in Work, and says so once the window has drawn.
        let opened = snapshot(vec![tab("1", Some("home")), tab("2", Some("work"))], "2");
        assert_eq!(calls(&manager.sync(&facts(&opened, &all, Some("home"), &last))), ["place 2 home"]);
        let joined = snapshot(vec![tab("1", Some("home")), tab("2", Some("home"))], "2");
        manager.sync(&facts(&joined, &all, Some("home"), &last));
        let shown = manager.command(&facts(&joined, &all, Some("home"), &last), "switch", "", "work");
        assert!(shown.contains(&SpaceEffect::Show { id: "work".into(), direction: None }));
        assert_eq!(calls(&shown), ["place 2 work"]);
        // Until Chromium has it there, nothing takes the window back to Home.
        assert!(manager.sync(&facts(&joined, &all, Some("work"), &last)).iter().all(|e| !matches!(e, SpaceEffect::Show { .. })));
        // Asked for once more, the space simply shows.
        let back = manager.command(&facts(&joined, &all, Some("home"), &last), "switch", "", "work");
        assert!(!calls(&back).iter().any(|call| call.starts_with("place")));
    }

    #[test]
    fn spaces_brought_from_another_browser_keep_their_tabs() {
        let (all, last) = (spaces(), BTreeMap::new());
        let mut manager = SpaceManager::default();
        let first = snapshot(vec![tab("1", Some("home"))], "1");
        manager.sync(&facts(&first, &all, Some("home"), &last));
        let arc = [Space::new("arc", "Trips", "🚀")];
        let effects = manager.bring(&facts(&first, &all, Some("home"), &last), &arc, false);
        let [SpaceEffect::Save { spaces: next, .. }] = &effects[..] else { panic!("{effects:?}") };
        assert_eq!(next.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["home", "work", "arc"]);
        // They arrive while Home shows, and stay where they were put.
        let filled = snapshot(vec![tab("1", Some("home")), tab("2", Some("arc")), tab("3", Some("arc"))], "1");
        assert!(calls(&manager.sync(&facts(&filled, next, Some("home"), &last))).is_empty());
        let shown = manager.brought(&facts(&filled, next, Some("home"), &last), "arc");
        assert!(shown.contains(&SpaceEffect::Show { id: "arc".into(), direction: None }));
        // In place of a first space nobody used.
        let effects = manager.bring(&facts(&first, &all, Some("home"), &last), &arc, true);
        assert!(matches!(&effects[..], [SpaceEffect::Save { spaces, .. }] if spaces.len() == 1));
        let many: Vec<Space> = (0..MAX_SPACES).map(|n| Space::new(format!("s{n}"), "S", "star")).collect();
        assert!(matches!(&manager.bring(&facts(&first, &all, Some("home"), &last), &many, false)[..], [SpaceEffect::Fail(_)]));
    }

    #[test]
    fn new_tabs_matches_set_membership_through_reorders_deletions_and_inserts() {
        let rows = |order: &str| snapshot(order.chars().map(|id| tab(&id.to_string(), None)).collect(), "");
        let orders = ["", "a", "ab", "abc", "cab", "ac", "bc", "bca", "adbc", "acdb", "dabce", "dcba"];
        for before in orders {
            for after in orders {
                let mut manager = SpaceManager::default();
                assert!(manager.new_tabs(&rows(before)).is_empty());
                manager.placing = before.chars().map(|id| (id.to_string(), "work".into())).collect();
                let next = rows(after);
                let fresh = manager.new_tabs(&next).into_iter().map(|t| t.id.as_str()).collect::<String>();
                let expected = after.chars().filter(|id| !before.contains(*id)).collect::<String>();
                assert_eq!(fresh, expected, "{before} to {after}");
                assert_eq!(manager.seen.as_ref().unwrap().concat(), after);
                for id in before.chars() {
                    assert_eq!(manager.placing.contains_key(&id.to_string()), after.contains(id));
                }
                assert!(manager.new_tabs(&next).is_empty());
            }
        }
    }

    #[test]
    fn a_reordered_tab_keeps_its_pending_space_until_acknowledged_or_closed() {
        let (all, last) = (spaces(), BTreeMap::new());
        let mut manager = SpaceManager::default();
        let sync =
            |manager: &mut SpaceManager, tabs| calls(&manager.sync(&facts(&snapshot(tabs, "a"), &all, Some("home"), &last)));
        let a = tab("a", Some("home"));
        let b = tab("b", Some("work"));
        sync(&mut manager, vec![a.clone()]);
        assert_eq!(sync(&mut manager, vec![a.clone(), b.clone()]), ["place b home"]);
        assert!(sync(&mut manager, vec![b.clone(), a.clone()]).is_empty());
        assert!(manager.placing.contains_key("b"));
        sync(&mut manager, vec![tab("b", Some("home")), a.clone()]);
        assert!(manager.placing.is_empty());
        sync(&mut manager, vec![a.clone()]);
        assert_eq!(sync(&mut manager, vec![a.clone(), b]), ["place b home"]);
        sync(&mut manager, vec![a]);
        assert!(manager.placing.is_empty());
    }

    #[test]
    fn a_tab_chosen_in_another_space_shows_that_space() {
        let (all, last) = (spaces(), BTreeMap::new());
        let snap = snapshot(vec![tab("1", Some("home")), tab("2", Some("work"))], "2");
        let effects = SpaceManager::default().sync(&facts(&snap, &all, Some("home"), &last));
        assert_eq!(effects, [SpaceEffect::Show { id: "work".into(), direction: None }]);
    }

    #[test]
    fn switching_shows_the_last_selected_tab_or_opens_one() {
        let (all, mut last) = (spaces(), BTreeMap::new());
        let snap = snapshot(vec![tab("1", Some("home")), tab("2", Some("work")), tab("3", Some("work"))], "1");
        last.insert("work".to_owned(), "2".to_owned());
        let mut manager = SpaceManager::default();
        let effects = manager.switch_to(&facts(&snap, &all, Some("home"), &last), "work", Some(1));
        assert_eq!(effects[0], SpaceEffect::Show { id: "work".into(), direction: Some(1) });
        assert_eq!(calls(&effects), ["show 2"]);
        // While it arrives, the old active tab doesn't pull the window back.
        assert!(!manager.sync(&facts(&snap, &all, Some("work"), &last)).iter().any(|e| matches!(e, SpaceEffect::Show { .. })));
        let empty = snapshot(vec![tab("1", Some("home"))], "1");
        let effects = SpaceManager::default().switch_to(&facts(&empty, &all, Some("home"), &last), "work", None);
        assert_eq!(calls(&effects), ["new tab"]);
    }

    #[test]
    fn closing_the_space_showing_moves_to_its_neighbour_and_closes_its_tabs() {
        let (all, last) = (spaces(), BTreeMap::new());
        let snap = snapshot(vec![tab("1", Some("home")), tab("2", Some("work"))], "2");
        let effects = SpaceManager::default().close(&facts(&snap, &all, Some("work"), &last), "work");
        assert!(effects.iter().any(|e| matches!(e, SpaceEffect::Show { id, .. } if id == "home")));
        assert!(effects.iter().any(
            |e| matches!(e, SpaceEffect::Save { spaces, closed: Some(closed) } if spaces.len() == 1 && closed[0].id == "work")
        ));
        assert_eq!(calls(&effects), ["show 1", "close 2"]);
        // Alone in a window of its own data, it gives way to a space with other data.
        let mut own = spaces();
        own[1].data = Some("work-data".into());
        let mut theirs = snapshot(vec![tab("5", Some("work"))], "5");
        theirs.data = Some("work-data".into());
        let effects = SpaceManager::default().close(&facts(&theirs, &own, Some("work"), &last), "work");
        assert!(matches!(&effects[0], SpaceEffect::Ask(Request::SpacesShowData { space_id, .. }) if space_id == "home"));
        assert_eq!(calls(&effects), ["close 5"]);
        let one = [Space::new("home", "Home", "house")];
        let effects = SpaceManager::default().close(&facts(&snap, &one, Some("home"), &last), "home");
        assert_eq!(effects, [SpaceEffect::Fail("Merlin keeps at least one space".into())]);
    }

    #[test]
    fn a_saved_space_opened_here_becomes_a_space_and_one_space_keeps_each_saved_name() {
        let (all, last) = (spaces(), BTreeMap::new());
        let snap = snapshot(vec![tab("1", Some("home"))], "1");
        let mut manager = SpaceManager::default();
        let effects = manager.command(&facts(&snap, &all, Some("home"), &last), "opened", "research", "s9");
        assert!(matches!(&effects[0], SpaceEffect::Save { spaces, .. }
            if spaces.last().is_some_and(|s| s.id == "s9" && s.saved.as_deref() == Some("research"))));
        // Its tabs aren't strays while it opens.
        let opening = snapshot(vec![tab("1", Some("home")), tab("2", Some("s9"))], "1");
        assert!(!calls(&manager.sync(&facts(&opening, &all, Some("home"), &last))).iter().any(|c| c.starts_with("place 2")));
        let effects = manager.command(&facts(&snap, &all, Some("home"), &last), "saved", "notes", "work");
        assert!(matches!(&effects[..], [SpaceEffect::Save { spaces, .. }] if spaces[1].saved.as_deref() == Some("notes")));
    }

    #[test]
    fn deleting_a_space_with_data_of_its_own_deletes_the_data_once_confirmed() {
        let mut all = spaces();
        all[1].data = Some("work-data".into());
        let last = BTreeMap::new();
        let snap = snapshot(vec![tab("1", Some("home"))], "1");
        let own = facts(&snap, &all, Some("home"), &last);
        assert_eq!(
            SpaceManager::default().delete(&own, "work", Some("work-data")),
            [SpaceEffect::DeleteData { space: "work".into(), data: "work-data".into() }]
        );
        assert!(matches!(&SpaceManager::default().delete(&own, "work", None)[..], [SpaceEffect::Fail(_)]));
        // Sharing Home's data, it is only forgotten: not put aside as Close does.
        let effects = SpaceManager::default().delete(&facts(&snap, &spaces(), Some("home"), &last), "work", None);
        assert_eq!(effects, [SpaceEffect::Save { spaces: vec![spaces()[0].clone()], closed: None }]);
        let moved = SpaceManager::default().move_space(&own, "work", 0);
        assert!(matches!(&moved[..], [SpaceEffect::Save { spaces, .. }] if spaces[0].id == "work"));
    }

    #[test]
    fn private_windows_and_pop_ups_have_no_spaces() {
        let (all, last) = (spaces(), BTreeMap::new());
        let mut snap = snapshot(vec![tab("1", None)], "1");
        snap.private = true;
        assert_eq!(SpaceManager::default().sync(&facts(&snap, &all, Some("home"), &last)), [SpaceEffect::SetActive(None)]);
        assert_eq!(
            SpaceManager::default().command(&facts(&snap, &all, None, &last), "next", "", ""),
            [SpaceEffect::Fail("This window has no spaces".into())]
        );
    }
}
