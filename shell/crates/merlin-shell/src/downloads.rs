//! Downloads (`library/DownloadsPopover.tsx`, `DownloadRow.tsx`,
//! `DownloadFlights.tsx`): recent downloads under their button, as Ardia
//! draws them, and each new download's icon flying into that button.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Context, Entity, Global, RenderImage, SharedString, Task, Window, div, img, prelude::*};
use merlin_protocol::vocabulary::DownloadAction;
use merlin_protocol::{Call, Download, DownloadState, Request};
use merlin_state::format::{download_line, download_status, file_extension, percent};
use merlin_state::store::{AnchorName, Panel, PopoverName};
use merlin_state::surfaces::{PopoverLayer, overlays};
use merlin_theme::Role;
use merlin_theme::chrome::GlassState;
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::waiting::bar;
use merlin_theme::motion::{curve, duration, flight, spring, telling};
use merlin_theme::tokens::{geometry, opacity, space};
use merlin_ui::fold::fold;
use merlin_ui::glyph::{swap, tick, tick_at, use_swap};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::leaving::{Ghost, Passage, ROW_LEAVES, departing, use_held};
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::motion::{flight_at, use_hover_fade, use_since, use_spring, use_tween};
use merlin_ui::popover::{Frame, Popover, PopoverLook, auto_placement};
use merlin_ui::pour::use_pour;
use merlin_ui::press::Interaction;
use merlin_ui::progress::ProgressBar;
use merlin_ui::rows::{MenuTextButton, PopoverRow, menu_section, menu_separator, popover_body, row_fill};
use merlin_ui::skeleton::Arriving;
use merlin_ui::style::{Space, TextVariant, Tokens, pt, text, theme};

use crate::model::WindowModel;

/// The most downloads the popover lists; the Library has the rest.
const RECENT: usize = 8;
/// The most icons in the air at once; more downloads starting together only count in the button.
const MAX_FLIGHTS: usize = 3;

/// Finder's icons, by extension, size and scale: one drawing each, shared
/// by every window.
#[derive(Default)]
struct FileIcons(HashMap<(String, u32, u32), Option<Arc<RenderImage>>>);

impl Global for FileIcons {}

fn file_icon_image(name: &str, side: f32, scale: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = (file_extension(name), side.to_bits(), scale.to_bits());
    let icons = cx.default_global::<FileIcons>();
    if let Some(image) = icons.0.get(&key) {
        return image.clone();
    }
    let image = merlin_macos::files::render_file_icon(&key.0, f64::from(side), f64::from(scale))
        .and_then(|bitmap| merlin_ui::artwork::bitmap(bitmap.width, bitmap.height, bitmap.bgra));
    icons.0.insert(key, image.clone());
    image
}

/// The file's own Finder icon, by its type, `side` points square.
pub fn file_icon(name: &str, side: f32, faded: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let image = file_icon_image(name, side, window.scale_factor(), cx);
    div()
        .size(pt(side))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .when(faded, |slot| slot.opacity(opacity::DISABLED))
        .child(match image {
            Some(image) => img(image).size(pt(side)).into_any_element(),
            None => {
                icon("doc", Role::IconSecondary, IconSize::Regular, IconWeight::Regular, &theme, window, cx).into_any_element()
            }
        })
        .into_any_element()
}

/// A row's round action, drawn as Ardia draws them: a filled SF Symbol circle.
fn row_button(
    id: SharedString,
    symbol: &'static str,
    // Another symbol it turns into, and whether it has.
    other: Option<(&'static str, bool)>,
    label: &'static str,
    on_press: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx);
    let id = gpui::ElementId::Name(id);
    let interaction = Interaction::of(&id, window, cx);
    let (hovered, pressed) = (interaction.hovered(cx), interaction.pressed(cx));
    let warm = use_hover_fade((id.clone(), "warmth"), hovered, theme.reduce_motion, window, cx) as f32;
    let glyph = |symbol, window: &mut Window, cx: &mut App| {
        icon(symbol, Role::IconPrimary, IconSize::Small, IconWeight::Regular, &theme, window, cx).into_any_element()
    };
    let mark = match other {
        None => glyph(symbol, window, cx),
        Some((other, turned)) => {
            let turned = use_swap((id.clone(), "turned"), turned, theme.reduce_motion, window, cx);
            swap(glyph(symbol, window, cx), glyph(other, window, cx), turned)
        }
    };
    let button = div()
        .id(id)
        .relative()
        .size(pt(geometry::ROW_BUTTON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .when(pressed, |b| b.opacity(opacity::PRESSED))
        .when(warm > 0.0, |b| {
            b.child(div().absolute().inset_0().opacity(warm).children(row_fill(GlassState::Lit, Role::RowHover, &theme)))
        })
        .child(mark);
    interaction
        .wire(button, true)
        .role(gpui::Role::Button)
        .aria_label(label)
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            on_press(cx);
        })
        .into_any_element()
}

/// A finished download being dragged: its file's icon follows the pointer
/// until it leaves the window, where macOS carries the file on.
#[derive(Clone, Debug)]
struct DraggedFile {
    path: std::path::PathBuf,
    name: String,
}

impl Render for DraggedFile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        file_icon(&self.name, geometry::FILE_DRAG, false, window, cx)
    }
}

/// Library rows outside the recent snapshot need an explicit refresh after removal.
pub(crate) type OnRemoved = Rc<dyn Fn(&mut App)>;

/// Picks a row; with true, everything up to it.
type OnPick = Rc<dyn Fn(bool, &mut App)>;
/// Takes a row out of the list, where that can be undone.
type OnForget = Rc<dyn Fn(&mut App)>;

/// What the Library adds to a download's row.
#[derive(Default)]
pub(crate) struct Listed {
    /// Drawn in place of the file's icon.
    pub mark: Option<AnyElement>,
    pub pick: Option<OnPick>,
    /// Bars this wide stood for its words until it came.
    pub arriving: Option<(Arriving, f32, f32)>,
    pub on_removed: Option<OnRemoved>,
    pub on_forget: Option<OnForget>,
}

pub(crate) fn forgettable(status: &str) -> bool {
    matches!(status, "done" | "cancelled" | "removed" | "failed")
}

fn part(d: &Download, name: &str) -> gpui::ElementId {
    gpui::ElementId::Name(format!("download-{}-{name}", d.id).into())
}

/// One that arrives while it is looked at fills its bar, which folds away;
/// its button goes and a tick draws itself on the file. Says whether the bar
/// still fills, and how long ago it was full.
fn arrival(d: &Download, window: &mut Window, cx: &mut App) -> (Option<Duration>, bool, Option<Duration>) {
    let done = download_status(d) == "done";
    let reduce = theme(cx).reduce_motion;
    let arrived = use_since(part(d, "arrived"), done, true, window, cx).filter(|_| done && !reduce);
    let settled = arrived.map(|since| since.checked_sub(bar::DONE));
    if settled == Some(None) {
        window.request_animation_frame();
    }
    (arrived, settled == Some(None), settled.flatten())
}

/// The file's icon, with the tick of one that has just arrived.
pub(crate) fn file_mark(d: &Download, window: &mut Window, cx: &mut App) -> AnyElement {
    let (_, _, settled) = arrival(d, window, cx);
    let file = file_icon(&d.name, geometry::FILE_ICON, download_status(d) == "removed", window, cx);
    let Some(since) = settled else { return file };
    let theme = theme(cx);
    div().relative().child(file).child(arrived_mark(part(d, "tick"), since, &theme, window, cx)).into_any_element()
}

/// One download, as in Ardia's downloads panel: the file's icon, its name
/// and one quiet line (its size once done), a thin progress bar while it
/// arrives. Show in Finder appears on hover; everything else is in the
/// right-click menu.
pub(crate) fn download_row(
    model: &Entity<WindowModel>,
    d: Download,
    listed: Listed,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Listed { mark, pick, arriving, on_removed, on_forget } = listed;
    let theme = theme(cx);
    let status = download_status(&d);
    let running = status == "progress" || status == "paused";
    let removed = status == "removed";
    let dangerous = status == "dangerous";
    let done = status == "done";
    let act = |action: DownloadAction| {
        let (model, id, refresh) = (model.clone(), d.id.clone(), on_removed.clone());
        move |cx: &mut App| model.update(cx, |model, cx| model.download_action(&id, action, refresh.clone(), cx))
    };
    let key = |part: &str| SharedString::from(format!("download-{}-{part}", d.id));
    let reduce = theme.reduce_motion;
    let (arrived, filling, _) = arrival(&d, window, cx);
    let trailing = if dangerous {
        let discard = act(DownloadAction::Discard);
        Some(
            div()
                .mr(pt(-space::SM))
                .child(MenuTextButton::new(gpui::ElementId::Name(key("discard")), "Discard", move |_, _, cx| discard(cx)))
                .into_any_element(),
        )
    } else if running || filling {
        let paused = status == "paused";
        let there = use_tween(
            gpui::ElementId::Name(key("buttons")),
            if running { 1.0 } else { 0.0 },
            duration::BASE,
            curve::EXIT,
            reduce,
            window,
            cx,
        );
        Some(
            Ghost::new(
                !running,
                div()
                    .flex()
                    .flex_row()
                    .opacity(there as f32)
                    .child(row_button(
                        key("pause"),
                        "pause.circle.fill",
                        Some(("play.circle.fill", paused)),
                        if paused { "Resume" } else { "Pause" },
                        act(DownloadAction::Pause),
                        window,
                        cx,
                    ))
                    .child(row_button(
                        key("cancel"),
                        "xmark.circle.fill",
                        None,
                        "Cancel",
                        act(DownloadAction::Cancel),
                        window,
                        cx,
                    )),
            )
            .into_any_element(),
        )
    } else {
        None
    };
    // It takes the place of the two that go, once the bar is full.
    let hover = (done && !filling).then(|| {
        row_button(key("show"), "magnifyingglass.circle.fill", None, "Show in Finder", act(DownloadAction::Show), window, cx)
    });
    let preparing = d.name.is_empty();
    let title = if preparing { "Preparing…".to_owned() } else { d.name.clone() };
    let title_tone = if removed {
        Role::TextSecondary
    } else if status == "failed" {
        Role::TextDanger
    } else {
        Role::TextPrimary
    };
    let detail_tone = if dangerous || status == "failed" { Role::TextDanger } else { Role::TextSecondary };
    let leading = mark.unwrap_or_else(|| file_mark(&d, window, cx));
    let mut row = PopoverRow::new(gpui::ElementId::Name(key("row")), title)
        .detail(download_line(&d))
        .strike(removed)
        .busy(preparing && running)
        .tones(title_tone, detail_tone)
        .leading(leading)
        .label(if done { format!("Open {}", d.name) } else { d.name.clone() });
    if let Some(trailing) = trailing {
        row = row.trailing(trailing);
    }
    if let Some(hover) = hover {
        row = row.hover_trailing(hover);
    }
    if let Some((arriving, title, detail)) = arriving {
        row = row.arriving(arriving, title, detail);
    }
    if let Some(pick) = pick.clone() {
        row = row.on_space(Some(Rc::new(move |_, cx| pick(false, cx))));
    }
    if done {
        let (open, pick) = (act(DownloadAction::Open), pick);
        row = row.on_click(move |event, _, cx| {
            if !crate::library::picks(&pick, event.modifiers(), cx) {
                open(cx);
            }
        });
    } else if let Some(pick) = pick {
        // There is nothing to open, but it can be picked like the others.
        row = row.with_press(move |press| {
            press.on_mouse_down(gpui::MouseButton::Left, move |event, _, cx| {
                crate::library::picks(&Some(pick.clone()), event.modifiers, cx);
            })
        });
    }
    // A finished file drags out of the window as Finder's would: to the
    // desktop, Mail or a page's upload field.
    if let Some(path) = d.path.clone().filter(|path| done && !path.is_empty()) {
        let file = DraggedFile { path: path.into(), name: d.name.clone() };
        row = row.with_press(move |press| {
            press.on_drag(file, |file, _, _, cx| cx.new(|_| file.clone())).external_drag_payload(|file: &DraggedFile, _, _| {
                file.path.exists().then(|| {
                    gpui::ExternalDragPayload::Files(gpui::FileDragPaths::new([(file.path.clone(), file.path.is_dir())]))
                })
            })
        });
    }
    let value = if done { Some(1.0) } else { percent(d.received, d.total).map(|p| f64::from(p) / 100.0) };
    let bar = fold(gpui::ElementId::Name(key("bar")), running || filling, reduce, window, cx, |_, _| {
        let track = ProgressBar::new(gpui::ElementId::Name(key("progress")), value).paused(status == "paused").done(arrived);
        // As it folds away it keeps the length it had beside those two.
        let freed = match (running || filling, done) {
            (true, _) => 0.0,
            (false, true) => geometry::ROW_BUTTON + (geometry::ROW_BUTTON - geometry::ROW_GLYPH) / 2.0,
            (false, false) => geometry::ROW_BUTTON * 2.0 + geometry::PANEL_ICON_GAP,
        };
        div().pt(pt(space::XS)).pb(pt(space::HAIR)).mr(pt(freed)).child(track).into_any_element()
    });
    row = row.children(bar);
    let left = model.read(cx).download_left(&d.id);
    let off = gpui::ElementId::Name(key("off"));
    let menu_model = model.clone();
    let row = context_menu(div().id(gpui::ElementId::Name(key("menu"))).flex_none().child(row), move |_, cx| {
        menu_model.update(cx, |model, cx| model.download_menu(&d, on_removed.clone(), on_forget.clone(), cx));
    });
    departing(off, left.map(Passage::Out), reduce, row, window, cx)
}

/// The tick on a file that has just arrived: its disc pops up, then the
/// tick draws itself.
fn arrived_mark(
    id: gpui::ElementId,
    since: std::time::Duration,
    theme: &merlin_theme::Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    // Grown from nothing on the frame it first shows.
    let seen = window.use_keyed_state((id.clone(), "seen"), cx, |_, _| false);
    let first = !seen.update(cx, |seen, _| std::mem::replace(seen, true));
    if first {
        window.request_animation_frame();
    }
    let grown = use_spring(id, spring::pop(), if first { 0.0 } else { 1.0 }, false, window, cx);
    let (drawn, drawing) = tick_at(since, false);
    if drawing {
        window.request_animation_frame();
    }
    div()
        .absolute()
        .right(pt(-space::XS))
        .bottom(pt(-space::HAIR))
        .size(pt(geometry::ARRIVED_MARK))
        .rounded_full()
        .fill(Role::Success, theme)
        .flex()
        .items_center()
        .justify_center()
        .opacity(grown.clamp(0.0, 1.0) as f32)
        .scale(grown.max(0.0) as f32)
        .child(tick(drawn, IconSize::Chevron, Role::TextOnAccent, theme))
}

/// Recent downloads under their button: "Recent downloads" with Clear, the
/// files, and "View all downloads" for the rest. It opens downwards, or
/// upwards from the bottom of a narrow sidebar.
pub fn downloads_popover(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = panel_theme(&theme(cx));
    let (open, anchor, bounds, downloads) = {
        let model = model.read(cx);
        let state = model.state();
        let anchor = state.anchors.get(&AnchorName::Downloads).map(|r| Frame {
            x: r.x as f32,
            y: r.y as f32,
            width: r.width as f32,
            height: r.height as f32,
        });
        let open = model.shown_popover() == Some(PopoverLayer::Shell(PopoverName::Downloads));
        let downloads = model.snapshot().map(|s| s.downloads.clone()).unwrap_or_default();
        (open, anchor, (state.window_size.0 as f32, state.window_size.1 as f32), downloads)
    };
    let placement = auto_placement(anchor, bounds.1, anchor.is_some_and(|a| a.x >= bounds.0 / 2.0));
    let held = use_held(
        "downloads-held",
        (open && anchor.is_some()).then_some(anchor),
        telling::panel::GONE,
        theme.reduce_motion,
        window,
        cx,
    );
    let leaving = held.is_some_and(|held| held.leaving);
    let anchor = held.map_or(anchor, |held| held.value);
    let close = model.clone();
    let mut popover = Popover::new("downloads-popover", "Downloads", open, anchor, bounds, move |_, _, cx| {
        close.update(cx, |model, cx| model.close_popover(cx));
    })
    .toggled_by_anchor()
    .look(PopoverLook::Plain)
    .placement(placement)
    .leaving(leaving)
    .width(geometry::POPOVER);
    if held.is_some() {
        let pour = use_pour("downloads-pour", !leaving, theme.reduce_motion, window, cx);
        let landing = pour.landing().clone();
        let clearable = downloads.iter().any(|d| forgettable(&download_status(d)));
        let clear = model.clone();
        let trailing = clearable.then(|| {
            MenuTextButton::new("downloads-clear", "Clear", move |_, _, cx| {
                clear.update(cx, |model, cx| model.clear_downloads(cx))
            })
            .into_any_element()
        });
        let head = landing.row(menu_section("Recent downloads", trailing, &theme));
        let rows: Vec<AnyElement> = downloads
            .iter()
            .take(RECENT)
            .map(|d| landing.row(download_row(model, (**d).clone(), Listed::default(), window, cx)).into_any_element())
            .collect();
        let none = rows.is_empty().then(|| {
            landing.row(popover_body(Space::Sm).child(text(
                "No recent downloads",
                TextVariant::Row,
                Some(Role::TextSecondary),
                &theme,
            )))
        });
        let all = model.clone();
        let foot = landing.row(
            div().child(menu_separator(&theme)).child(
                MenuTextButton::new("downloads-all", "View all downloads", move |_, _, cx| {
                    all.update(cx, |model, cx| model.open_panel(Panel::Downloads, cx));
                })
                .footer(),
            ),
        );
        popover = popover.child(head).children(none).children(rows).child(foot);
        if let Some(button) = anchor {
            popover = popover.pours(pour, button);
        }
    }
    popover.into_any_element()
}

/// One file's icon in the air.
#[derive(Clone, Debug)]
struct Flight {
    name: String,
    started: Instant,
    from: (f64, f64),
}

/// When a download starts, its file's icon lifts off where the pointer was
/// pressed for it and flies into the downloads button, as in Safari, so it is
/// clear where the file went. Only downloads that start while the window is open fly, and only
/// when the button is on screen.
pub fn download_flights(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let (ids, started, anchor, from, shown) = {
        let model = model.read(cx);
        let snapshot = model.snapshot()?;
        let state = model.state();
        let anchor = state.anchors.get(&AnchorName::Downloads).copied();
        // The button is in the sidebar or the strip across the top, both
        // hidden with the tabs unless they are out of the window's edge.
        let shown = (!snapshot.modal.sidebar_hidden.unwrap_or(false) || state.peeking)
            && !snapshot.fullscreen.unwrap_or(false)
            && anchor.is_some();
        let ids: Vec<String> = snapshot.downloads.iter().map(|d| d.id.clone()).collect();
        let started: Vec<(String, String)> = snapshot
            .downloads
            .iter()
            .filter(|d| d.state == DownloadState::Progress)
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect();
        let pressed = model.host.and_then(merlin_macos::window_state::pressed).filter(|(_, ago)| *ago < flight::FROM_PRESS);
        let size = state.window_size;
        (ids, started, anchor, pressed.map_or((size.0 / 2.0, size.1 / 2.0), |(at, _)| at), shown)
    };
    let state = window.use_keyed_state("download-flights", cx, |_, _| (None::<HashSet<String>>, Vec::<Flight>::new()));
    let reduce = theme(cx).reduce_motion;
    let flights = state.update(cx, |(seen, flights), _| {
        match seen {
            None => *seen = Some(ids.iter().cloned().collect()),
            Some(known) => {
                let new: Vec<Flight> = started
                    .iter()
                    .filter(|(id, _)| !known.contains(id))
                    .map(|(_, name)| Flight { name: name.clone(), started: Instant::now(), from })
                    .collect();
                known.extend(ids.iter().cloned());
                if shown && !new.is_empty() {
                    flights.extend(new);
                    let extra = flights.len().saturating_sub(MAX_FLIGHTS);
                    flights.drain(..extra);
                }
            }
        }
        flights.clone()
    });
    let anchor = anchor?;
    if flights.is_empty() {
        return None;
    }
    let to = (anchor.x + anchor.width / 2.0, anchor.y + anchor.height / 2.0);
    let side = geometry::FLYING_ICON;
    let mut landed = 0;
    let mut icons = Vec::new();
    for flight in &flights {
        let ((x, y, scale, alpha), done) = flight_at(flight.started.elapsed(), flight.from, to, reduce);
        if done {
            landed += 1;
            continue;
        }
        icons.push(
            div()
                .absolute()
                .left(pt(x as f32 - side / 2.0))
                .top(pt(y as f32 - side / 2.0))
                .size(pt(side))
                .opacity(alpha as f32)
                .scale(scale as f32)
                .child(file_icon(&flight.name, side, false, window, cx))
                .into_any_element(),
        );
    }
    if landed > 0 {
        state.update(cx, |(_, flights), _| flights.retain(|f| !flight_at(f.started.elapsed(), f.from, to, reduce).1));
        let model = model.clone();
        cx.defer(move |cx| model.update(cx, |model, cx| model.download_landed(landed, cx)));
    }
    if icons.is_empty() {
        return None;
    }
    window.request_animation_frame();
    Some(div().absolute().inset_0().children(icons).into_any_element())
}

impl WindowModel {
    /// The popover showing, once a question and the command menu (which
    /// go first) have been answered.
    pub fn shown_popover(&self) -> Option<PopoverLayer> {
        let state = self.state();
        overlays(self.snapshot()?, state.panel, state.popover, state.revealed_prompt_id.as_deref()).popover
    }

    /// Does `action` to a download; a failure shows as a notice. One taken
    /// out of its list slides off first, then `on_removed` is told.
    pub fn download_action(&mut self, id: &str, action: DownloadAction, on_removed: Option<OnRemoved>, cx: &mut Context<Self>) {
        let call = Call::DownloadsAct { download_id: id.to_owned(), action };
        if !matches!(action, DownloadAction::Forget | DownloadAction::Discard) {
            self.run(call, cx);
            return;
        }
        let gone = self.depart([id.to_owned()], ROW_LEAVES, cx);
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            gone.await;
            let taken = this.update(cx, |model, cx| {
                let taken = model.run(call, cx);
                if !taken {
                    model.departing_downloads.remove(&id);
                }
                taken
            });
            if let (Ok(true), Some(refresh)) = (taken, on_removed) {
                cx.update(|cx| refresh(cx));
            }
        })
        .detach();
    }

    /// Sends downloads off their list, one just after another; ready
    /// `after` the last has set off.
    fn depart(&mut self, ids: impl IntoIterator<Item = String>, after: Duration, cx: &mut Context<Self>) -> Task<()> {
        self.departing_downloads.retain(|_, since| since.elapsed() < duration::FORGOTTEN);
        if theme(cx).reduce_motion {
            return Task::ready(());
        }
        let mut ids = ids.into_iter().peekable();
        if ids.peek().is_none() {
            return Task::ready(());
        }
        let mut at = Instant::now();
        for id in ids {
            self.departing_downloads.insert(id, at);
            at += duration::ROW_STAGGER;
        }
        cx.notify();
        let ready = at - duration::ROW_STAGGER + after;
        cx.background_executor().timer(ready.saturating_duration_since(Instant::now()))
    }

    /// How long ago a download set off from its list, while Chromium may
    /// still count it.
    fn download_left(&self, id: &str) -> Option<Duration> {
        let since = self.departing_downloads.get(id)?;
        Some(Instant::now().saturating_duration_since(*since)).filter(|since| *since < duration::FORGOTTEN)
    }

    /// New downloads' icons reached the downloads button, which nudges.
    pub fn download_landed(&mut self, count: u64, cx: &mut Context<Self>) {
        self.update_state(cx, |state| state.download_landings += count);
    }

    /// The downloads panel's Clear: forgets every download that is no
    /// longer arriving. The snapshot carries only the most recent ones, so
    /// the full list is asked for first: forgetting only those let the next
    /// older ones take their place, and Clear seemed to do nothing.
    ///
    /// The rows go one after another, and the panel folds away with the
    /// last. They are forgotten behind it, so it never says it is empty.
    pub fn clear_downloads(&mut self, cx: &mut Context<Self>) {
        let recent: Vec<Download> =
            self.snapshot().map(|s| s.downloads.iter().map(|d| (**d).clone()).collect()).unwrap_or_default();
        let listed = recent.iter().take(RECENT).filter(|d| forgettable(&download_status(d))).map(|d| d.id.clone());
        let going = self.depart(listed.collect::<Vec<_>>(), duration::ROW_CLOSE_DELAY + duration::FRAME * 2, cx);
        let answer = self.engine().request(&Request::DownloadsList {}, cx);
        cx.spawn(async move |this, cx| {
            going.await;
            let _ = this.update(cx, Self::close_popover);
            cx.background_executor().timer(telling::panel::GONE + duration::FRAME * 2).await;
            let all = match answer.await {
                Ok(merlin_protocol::Answer::Downloads(all)) => all,
                _ => recent,
            };
            let _ = this.update(cx, |model, cx| {
                for d in all.iter().filter(|d| forgettable(&download_status(d))) {
                    let call = Call::DownloadsAct { download_id: d.id.clone(), action: DownloadAction::Forget };
                    if !model.run(call, cx) {
                        break;
                    }
                }
            });
        })
        .detach();
    }

    /// A download's right-click menu: what its row buttons do, and what the
    /// panel leaves out.
    fn download_menu(
        &mut self,
        d: &Download,
        on_removed: Option<OnRemoved>,
        on_forget: Option<OnForget>,
        cx: &mut Context<Self>,
    ) {
        // The full Library also includes downloads older than the snapshot.
        let status = download_status(d);
        let running = status == "progress" || status == "paused";
        let mut items = vec![
            MenuItem::action("open", "Open").enabled(status == "done"),
            MenuItem::action("show", "Show in Finder").enabled(status == "done"),
        ];
        if running {
            items.push(MenuItem::action("pause", if status == "paused" { "Resume" } else { "Pause" }));
            items.push(MenuItem::action("cancel", "Cancel"));
        }
        if status == "failed" {
            items.push(MenuItem::action("retry", "Try Again"));
        }
        if status == "dangerous" {
            items.push(MenuItem::Action {
                id: "discard".into(),
                title: "Discard".into(),
                enabled: true,
                checked: false,
                destructive: true,
                symbol: None,
            });
        }
        items.push(MenuItem::Separator);
        if d.url.is_some() {
            items.push(MenuItem::action("copy", "Copy Download Link"));
        }
        items.push(MenuItem::action("forget", "Remove from List").enabled(forgettable(&status)));
        items.push(MenuItem::Separator);
        items.push(MenuItem::action("folder", "Open Downloads Folder"));
        let model = cx.entity();
        let (id, url) = (d.id.clone(), d.url.clone());
        show_menu(
            items,
            move |choice, cx| {
                let Some(choice) = choice else { return };
                let action = match choice.as_ref() {
                    "folder" => return model.update(cx, |model, cx| _ = model.run(Call::DownloadsOpenFolder {}, cx)),
                    "copy" => {
                        if let Some(url) = url {
                            model.update(cx, |model, cx| model.copy_link(url, None, cx));
                        }
                        return;
                    }
                    "open" => DownloadAction::Open,
                    "show" => DownloadAction::Show,
                    "pause" => DownloadAction::Pause,
                    "cancel" => DownloadAction::Cancel,
                    "retry" => DownloadAction::Retry,
                    "discard" => DownloadAction::Discard,
                    "forget" => match on_forget {
                        Some(forget) => return forget(cx),
                        None => DownloadAction::Forget,
                    },
                    _ => return,
                };
                model.update(cx, |model, cx| model.download_action(&id, action, on_removed, cx));
            },
            cx,
        );
    }
}
