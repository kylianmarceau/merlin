//! Bring your spaces from Arc: a card for each space Arc has on this Mac, in
//! its own colour with what comes along, and what its folders become. From
//! Settings › General, and once at the end of the first run when Arc was
//! chosen there.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, Entity, SharedString, Toggled, Window, div, prelude::*};
use merlin_state::arc_spaces::{ArcPage, ArcSpace, Folders, bring, bring_label, brought_text, page_title, read_arc_spaces};
use merlin_state::spaces::MAX_SPACES;
use merlin_state::store::Panel;
use merlin_theme::motion::{duration, presence, press_scale, spring};
use merlin_theme::tokens::{geometry, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{Button, ButtonVariant};
use merlin_ui::controls::{Segment, Segmented};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::use_held;
use merlin_ui::motion::{use_eased, use_spring};
use merlin_ui::overlay::{Sheet, sheet_body};
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, text, theme};

use crate::model::WindowModel;
use crate::onboarding_import::{Source, batch};
use crate::shell_tint::colour_sample;
use crate::sidebar_bookmarks::page_icon;
use crate::spaces::space_icon;
use crate::start_page::on_start_page;

pub const TITLE: &str = "Bring your spaces from Arc";

const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 604.0;
const INSET: f32 = space::XXL + space::XS;
/// Cards beside each other.
const ACROSS: usize = 3;
const GAP: f32 = space::MD + space::HAIR;
/// A card's height where there are more than fit beside each other.
const CARD: f32 = 372.0;
const TILE: f32 = 36.0;
const TILES_ACROSS: usize = 4;
const TILES: usize = 2 * TILES_ACROSS;
const LINE: f32 = 26.0;
/// The most lines a card gives its pinned tabs, and its open ones.
const LINES: usize = 4;
const TICK: f32 = 20.0;
/// How much of a card is left when it stays behind.
const LEFT_OUT: f32 = 0.45;

/// What was found, and what is to come.
#[derive(Debug)]
pub struct ArcSpaces {
    spaces: Rc<Vec<ArcSpace>>,
    chosen: Vec<bool>,
    folders: Folders,
    /// How many more spaces Merlin has room for.
    room: usize,
}

impl ArcSpaces {
    fn new(spaces: Vec<ArcSpace>, room: usize) -> Self {
        Self { chosen: (0..spaces.len()).map(|n| n < room).collect(), spaces: Rc::new(spaces), folders: Folders::default(), room }
    }

    fn picked(&self) -> impl Iterator<Item = &ArcSpace> {
        self.spaces.iter().zip(&self.chosen).filter_map(|(space, on)| on.then_some(space))
    }
}

impl WindowModel {
    /// Whether the window has only Merlin's first space, with nothing in it
    /// but favourites, which show in every space.
    fn spaces_unused(&self, cx: &App) -> bool {
        let prefs = crate::prefs::get(cx);
        let first = matches!(&prefs.spaces[..], [only] if only.name == "Home" && only.saved.is_none() && only.data.is_none());
        first
            && prefs.closed_spaces.is_empty()
            && self.snapshot().is_some_and(|s| s.tabs.iter().all(|tab| tab.pinned || on_start_page(tab)))
    }

    /// Looks for Arc's spaces and shows them.
    pub fn find_arc_spaces(&mut self, cx: &mut Context<Self>) {
        if self.finding_arc {
            return;
        }
        self.finding_arc = true;
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async { merlin_macos::onboarding_import::arc_spaces() }).await;
            let _ = this.update(cx, |model, cx| {
                model.finding_arc = false;
                match found {
                    Ok(raw) => model.show_arc_spaces(&raw, cx),
                    Err(message) => model.fail(message, cx),
                }
            });
        })
        .detach();
    }

    fn show_arc_spaces(&mut self, raw: &str, cx: &mut Context<Self>) {
        let there = if self.spaces_unused(cx) { Vec::new() } else { crate::prefs::get(cx).spaces.clone() };
        let found = read_arc_spaces(raw, &there, theme(cx).accent);
        if found.is_empty() {
            self.fail("Arc has no spaces on this Mac.", cx);
            return;
        }
        self.arc = Some(ArcSpaces::new(found, MAX_SPACES.saturating_sub(there.len())));
        self.open_panel(Panel::ArcSpaces, cx);
    }

    fn pick_arc_space(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(on) = self.arc.as_mut().and_then(|arc| arc.chosen.get_mut(at)) {
            *on = !*on;
            cx.notify();
        }
    }

    /// Brings the ones picked: the sheet goes, the spaces are there at once,
    /// and their tabs fill them behind it.
    fn bring_arc_spaces(&mut self, cx: &mut Context<Self>) {
        let Some(arc) = &self.arc else { return };
        let favourites: HashSet<String> = self
            .snapshot()
            .map(|s| s.tabs.iter().filter(|tab| tab.pinned).map(|tab| tab.url.clone()).collect())
            .unwrap_or_default();
        let brought = bring(arc.picked(), arc.folders, &favourites);
        let Some(first) = brought.spaces.first().map(|space| space.id.clone()) else { return };
        let instead = self.spaces_unused(cx);
        self.close_panel(cx);
        self.with_spaces(cx, |manager, facts| manager.bring(facts, &brought.spaces, instead));
        let engine = self.engine().clone();
        let names: Vec<String> = brought.spaces.into_iter().map(|space| space.name).collect();
        cx.spawn(async move |this, cx| {
            let mut start = Instant::now();
            let mut failure = None;
            for (category, entries) in &brought.batches {
                if let Err(message) = batch(&engine, Source::Spaces, category, entries) {
                    failure = Some(message);
                    break;
                }
                // The window keeps drawing and answering between batches.
                if start.elapsed() >= duration::IMPORT_SLICE {
                    cx.background_executor().timer(duration::IMPORT_YIELD).await;
                    start = Instant::now();
                }
            }
            let _ = this.update(cx, |model, cx| {
                model.read_snapshot(cx);
                model.with_spaces(cx, |manager, facts| manager.brought(facts, &first));
                match failure {
                    Some(message) => model.fail(message, cx),
                    None => model.say("checkmark", brought_text(&names), cx),
                }
            });
        })
        .detach();
    }
}

/// The sheet over the window, while it is open or on its way out.
pub fn arc_sheet(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let open = model.read(cx).state().panel == Some(Panel::ArcSpaces);
    let held = use_held("arc-held", open.then_some(()), presence::SHEET.exit, theme.reduce_motion, window, cx);
    let leaving = held.is_some_and(|held| held.leaving);
    if !open && !leaving {
        return None;
    }
    let (spaces, chosen, folders, room) = {
        let arc = model.read(cx).arc.as_ref()?;
        (arc.spaces.clone(), arc.chosen.clone(), arc.folders, arc.room)
    };
    let picked = chosen.iter().filter(|on| **on).count();
    let height = f32::from(window.viewport_size().height);
    let wide = WIDTH.min(f32::from(window.viewport_size().width) * merlin_ui::overlay::SHEET_WIDTH_LIMIT);
    let card_width = ((wide - 2.0 * INSET - (ACROSS - 1) as f32 * GAP) / ACROSS as f32).floor();
    let one_row = spaces.len() <= ACROSS;
    let cards: Vec<AnyElement> = spaces
        .iter()
        .enumerate()
        .map(|(at, space)| {
            div()
                .w(pt(card_width))
                .flex_none()
                .flex()
                .when(!one_row, |slot| slot.h(pt(CARD)))
                .child(card(model, at, space, chosen[at], &theme, window, cx))
                .into_any_element()
        })
        .collect();
    let row = div().flex().flex_row().justify_center().gap(pt(GAP));
    let body = if one_row {
        row.flex_1().min_h_0().px(pt(INSET)).children(cards).into_any_element()
    } else {
        let list = row.flex_wrap().justify_start().children(cards);
        div().flex_1().min_h_0().child(sheet_body("arc-cards", INSET, 0.0).child(list)).into_any_element()
    };
    let close = model.clone();
    let sheet = Sheet::frame("arc-spaces", TITLE, open, height, Role::SurfaceSheet, move |_, cx| {
        close.update(cx, |model, cx| model.close_panel(cx));
    })
    .leaving(leaving)
    .size(WIDTH, HEIGHT)
    .child(
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_t(Space::Xs)
                    .px(pt(INSET))
                    .pt(pt(INSET - space::XS))
                    .pb(pt(space::XL))
                    .child(text(TITLE, TextVariant::Display, None, &theme))
                    .child(text(
                        "Each one keeps its name, colour, folders and tabs. Your favourites show in all of them.",
                        TextVariant::Callout,
                        Some(Role::TextSecondary),
                        &theme,
                    )),
            )
            .child(body)
            .child(footer(model, &spaces, &chosen, picked, folders, room, &theme)),
    );
    Some(div().absolute().inset_0().child(sheet).into_any_element())
}

fn footer(
    model: &Entity<WindowModel>,
    spaces: &[ArcSpace],
    chosen: &[bool],
    picked: usize,
    folders: Folders,
    room: usize,
    theme: &Theme,
) -> impl IntoElement {
    let some = spaces.iter().zip(chosen).any(|(space, on)| *on && !space.folders().is_empty());
    let (become_model, not_now, go) = (model.clone(), model.clone(), model.clone());
    let crowded = picked > room;
    let left = if crowded {
        let words = match room {
            0 => format!("Merlin already has {MAX_SPACES} spaces, the most it keeps."),
            1 => format!("Merlin keeps {MAX_SPACES} spaces, so there is room for one more."),
            n => format!("Merlin keeps {MAX_SPACES} spaces, so there is room for {n} more."),
        };
        text(words, TextVariant::Body, Some(Role::TextDanger), theme).into_any_element()
    } else {
        let choices = vec![Segment::new(Folders::Groups, "Tab Groups"), Segment::new(Folders::Bookmarks, "Bookmarks")];
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_t(Space::Md)
            .when(some, |row| {
                row.child(text("Pinned folders become", TextVariant::Body, None, theme).flex_none()).child(
                    Segmented::new("arc-folders", "Pinned folders become", folders, choices).on_change(move |folders, _, cx| {
                        become_model.update(cx, |model, cx| {
                            if let Some(arc) = &mut model.arc {
                                arc.folders = folders;
                            }
                            cx.notify();
                        });
                    }),
                )
            })
            .into_any_element()
    };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Sm)
        .px(pt(INSET))
        .pt(pt(space::LG + space::XS))
        .pb(pt(space::XL))
        .child(div().flex_1().min_w_0().child(left))
        .child(
            Button::new("arc-not-now", "Not Now").on_click(move |_, _, cx| not_now.update(cx, |model, cx| model.close_panel(cx))),
        )
        .child(
            Button::new("arc-bring", bring_label(picked, spaces.len()))
                .variant(ButtonVariant::Primary)
                .disabled(picked == 0 || crowded)
                .on_click(move |_, _, cx| go.update(cx, |model, cx| model.bring_arc_spaces(cx))),
        )
}

/// "Work, 3 favourites, 2 folders, 5 pinned tabs, 4 open tabs".
fn spoken(space: &ArcSpace) -> String {
    let count = |n: usize, one: &str| match n {
        0 => String::new(),
        1 => format!(", 1 {one}"),
        n => format!(", {n} {one}s"),
    };
    format!(
        "{}{}{}{}{}",
        space.name,
        count(space.favourites.len(), "favourite"),
        count(space.folders().len(), "folder"),
        count(space.pinned.len(), "pinned tab"),
        count(space.open.len(), "open tab")
    )
}

/// A space, as it will look: pressed, it comes or stays behind.
fn card(
    model: &Entity<WindowModel>,
    at: usize,
    space: &ArcSpace,
    on: bool,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = gpui::ElementId::from(("arc-space", at));
    let interaction = Interaction::of(&id, window, cx);
    let reduce = theme.reduce_motion;
    let coming = use_eased((id.clone(), "coming"), on, reduce, window, cx) as f32;
    let press = interaction.scale(press_scale::CARD, window, cx);
    let wears = space.theme();
    let wash = div().absolute().inset_0().opacity(LEFT_OUT + (1.0 - LEFT_OUT) * coming).child(colour_sample(
        (id.clone(), "colour"),
        wears.as_ref(),
        Radius::Card.value(),
        window,
        cx,
    ));
    let head = div()
        .h(pt(geometry::CONTROL_COMPACT))
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Sm)
        .child(space_icon(&space.icon, Role::IconPrimary, IconSize::Regular, theme, window, cx))
        .child(text(space.name.clone(), TextVariant::BodyStrong, None, theme).flex_1().min_w_0().truncate())
        .child(tick(&id, on, theme, window, cx));

    let mut inside = div().flex_1().min_h_0().flex().flex_col().opacity(LEFT_OUT + (1.0 - LEFT_OUT) * coming);
    if !space.favourites.is_empty() {
        inside = inside.child(favourites(model, &space.favourites, theme, cx));
    }
    let folders = space.folders();
    if !space.pinned.is_empty() {
        let mut lines: Vec<AnyElement> = folders
            .iter()
            .map(|(name, count)| {
                let mark = icon("folder", Role::IconSecondary, IconSize::Small, IconWeight::Medium, theme, window, cx);
                line(mark.into_any_element(), (*name).to_owned(), Some(*count), theme)
            })
            .collect();
        lines.extend(space.loose().map(|page| page_line(model, page, theme, cx)));
        inside = inside.child(shelf("Pinned", lines, theme));
    }
    if !space.open.is_empty() {
        let lines = space.open.iter().map(|page| page_line(model, page, theme, cx)).collect();
        inside = inside.child(shelf("Open", lines, theme));
    }
    if space.favourites.is_empty() && space.pinned.is_empty() && space.open.is_empty() {
        inside = inside.child(div().px(pt(space::XS)).child(text(
            "No tabs in it yet",
            TextVariant::Body,
            Some(Role::TextSecondary),
            theme,
        )));
    }
    let pick = model.clone();
    let card = div()
        .id(id)
        .role(gpui::Role::CheckBox)
        .aria_label(spoken(space))
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .relative()
        .size_full()
        .radius(Radius::Card)
        .overflow_hidden()
        .cursor_pointer()
        .scale(press)
        .child(wash)
        .child(div().relative().size_full().p(pt(space::MD)).flex().flex_col().gap_t(Space::Sm).child(head).child(inside))
        .child(div().absolute().inset_0().radius(Radius::Card).border(pt(geometry::HAIRLINE)).border_color(color(
            theme.colors.get(if interaction.hovered(cx) { Role::BorderStrong } else { Role::BorderDefault }),
        )))
        .on_click(move |_, _, cx| pick.update(cx, |model, cx| model.pick_arc_space(at, cx)));
    interaction.wire(card, true).into_any_element()
}

fn tick(id: &gpui::ElementId, on: bool, theme: &Theme, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let filled = use_spring((id.clone(), "tick"), spring::pop(), if on { 1.0 } else { 0.0 }, theme.reduce_motion, window, cx);
    let shown = filled.clamp(0.0, 1.0) as f32;
    div()
        .relative()
        .flex_none()
        .size(pt(TICK))
        .child(
            div()
                .absolute()
                .inset_0()
                .radius(Radius::Pill)
                .border(pt(geometry::HAIRLINE))
                .border_color(color(theme.colors.get(Role::BorderStrong)))
                .opacity(1.0 - shown),
        )
        .when(shown > 0.0, |slot| {
            slot.child(
                div()
                    .absolute()
                    .inset_0()
                    .radius(Radius::Pill)
                    .fill(Role::Accent, theme)
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity((shown * 2.0).min(1.0))
                    .scale(filled as f32)
                    .child(icon("checkmark", Role::TextOnAccent, IconSize::Small, IconWeight::Semibold, theme, window, cx)),
            )
        })
}

/// The favourites as the sidebar has them, two rows at most.
fn favourites(model: &Entity<WindowModel>, pages: &[ArcPage], theme: &Theme, cx: &mut App) -> impl IntoElement {
    let more = pages.len().saturating_sub(TILES);
    let shown = if more > 0 { TILES - 1 } else { pages.len() };
    let across = pages.len().min(TILES_ACROSS);
    let tile = |content: AnyElement| {
        div()
            .h(pt(TILE))
            .flex_1()
            .radius(Radius::Tile)
            .fill(Role::FillControl, theme)
            .flex()
            .items_center()
            .justify_center()
            .child(content)
            .into_any_element()
    };
    let mut tiles: Vec<AnyElement> = pages[..shown].iter().map(|page| tile(page_icon(model, &page.url, cx))).collect();
    if more > 0 {
        let count = SharedString::from(format!("+{}", more + 1));
        tiles.push(tile(text(count, TextVariant::Caption, Some(Role::TextSecondary), theme).into_any_element()));
    }
    let mut rows = div().flex_none().flex().flex_col().gap(pt(space::XS + space::HAIR)).pb(pt(space::XS));
    let mut tiles = tiles.into_iter().peekable();
    while tiles.peek().is_some() {
        let mut row: Vec<AnyElement> = tiles.by_ref().take(across).collect();
        // The last row's tiles are as wide as the ones above.
        row.extend((row.len()..across).map(|_| div().flex_1().into_any_element()));
        rows = rows.child(div().flex().flex_row().gap(pt(space::XS + space::HAIR)).children(row));
    }
    rows
}

/// A heading and its lines; past the last that fits, how many more there are.
fn shelf(title: &'static str, mut lines: Vec<AnyElement>, theme: &Theme) -> impl IntoElement {
    if lines.len() > LINES {
        let more = lines.len() - (LINES - 1);
        lines.truncate(LINES - 1);
        lines.push(
            div()
                .h(pt(LINE))
                .flex()
                .items_center()
                .px(pt(space::XS))
                .child(text(format!("and {more} more"), TextVariant::Body, Some(Role::TextTertiary), theme))
                .into_any_element(),
        );
    }
    div()
        .flex_none()
        .flex()
        .flex_col()
        .child(
            div()
                .px(pt(space::XS))
                .pt(pt(space::XS))
                .pb(pt(space::HAIR))
                .child(text(title, TextVariant::Caption, Some(Role::TextTertiary), theme).weight(Weight::Semibold)),
        )
        .children(lines)
}

fn page_line(model: &Entity<WindowModel>, page: &ArcPage, theme: &Theme, cx: &mut App) -> AnyElement {
    line(page_icon(model, &page.url, cx), page_title(page), None, theme)
}

fn line(mark: AnyElement, name: String, count: Option<usize>, theme: &Theme) -> AnyElement {
    div()
        .h(pt(LINE))
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap_t(Space::Sm)
        .px(pt(space::XS))
        .child(div().w(pt(geometry::FAVICON)).flex_none().flex().justify_center().child(mark))
        .child(text(name, TextVariant::Body, None, theme).flex_1().min_w_0().truncate())
        .children(count.map(|count| text(count.to_string(), TextVariant::Caption, Some(Role::TextTertiary), theme).flex_none()))
        .into_any_element()
}
