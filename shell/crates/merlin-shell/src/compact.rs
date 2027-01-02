//! A compact window from any app: a shortcut chosen in Settings opens a field
//! over whatever is in front, and Return opens the page in a small window of
//! its own. "Open in Merlin" there moves it to a tab.
//!
//! To the eye the field itself becomes that window. It is drawn in a window of
//! Merlin's own, as large as both, where its pane grows to the place the
//! page's window has been given, unseen, and waits there until the page has
//! something to show. Then it makes way for the real one.

use std::time::Instant;

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, DisplayId, Entity, FocusHandle, Focusable, Global, KeyDownEvent, Render,
    SharedString, Subscription, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div,
    point, prelude::*, size,
};
use merlin_macos::hot_key::{self, Heard, Keys, Recorder};
use merlin_protocol::vocabulary::method;
use merlin_protocol::{Call, EngineEvent, Request, Transport};
use merlin_state::compact_search::CompactSearch;
use merlin_state::format::{address_parts, left_to_right, tab_title};
use merlin_state::hot_key::{Held, HotKey};
use merlin_state::omnibox::search_rows;
use merlin_state::prefs::{ShellPrefs, SimpleKey};
use merlin_state::security::{BadgeTone, security_badge};
use merlin_theme::chrome::{GlassRole, address_theme};
use merlin_theme::motion::telling::enlarge as motion;
use merlin_theme::motion::{curve, duration, presence};
use merlin_theme::tokens::{address_panel as panel, compact_field as token, geometry, space};
use merlin_theme::{Role, Theme};
use merlin_ui::address_panel::{RowShape, row_list};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::enlarge::{Enlarge, Pane as Opening, Place, Room, place};
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::icon::{IconSize, IconWeight};
use merlin_ui::keys::{Answer, Typing, sentence, use_keycaps};
use merlin_ui::motion::{use_deadline, use_hover_fade, use_tween};
use merlin_ui::overlay::{FormRow, popup_progress};
use merlin_ui::popover::Frame;
use merlin_ui::style::{TextVariant, ThemeScope, Tokens, Weight, color, pt, text, theme};
use merlin_ui::surface::{Elevation, PopoverSurface};
use merlin_ui::tooltip::TooltipSpec;
use merlin_ui::waiting::{TilesSize, tiles_then};

use crate::engine::AbiTransport;
use crate::gpui_app::{self, Windows};
use crate::host::{Made, made_at};
use crate::model::WindowModel;
use crate::settings::{Data, Pane, row_id};
use crate::suggestions::{Around, Listed, PanelList};

/// The shortcut macOS has given Merlin, and the field while it is open.
#[derive(Default)]
struct Compact {
    key: Option<HotKey>,
    /// Another app has the chosen one.
    refused: bool,
    /// One is being chosen, so none is listened for.
    choosing: bool,
    window: Option<WindowHandle<CompactField>>,
}

impl Global for Compact {}

/// Listens for the saved shortcut, and for another once it is changed.
pub fn install(cx: &mut App) {
    cx.set_global(Compact::default());
    follow(cx);
    cx.observe_global::<crate::prefs::Prefs>(follow).detach();
}

fn follow(cx: &mut App) {
    let chosen = crate::prefs::get(cx).compact_key.clone();
    let compact = cx.global_mut::<Compact>();
    let wanted = chosen.filter(|_| !compact.choosing);
    if compact.key == wanted {
        return;
    }
    compact.key.clone_from(&wanted);
    compact.refused = match wanted {
        Some(key) => {
            let Held { control, option, shift, command } = key.held;
            let keys = Keys { code: key.code, control, option, shift, command };
            !hot_key::listen(keys, || gpui_app::later(toggle))
        }
        None => {
            hot_key::stop();
            false
        }
    };
}

/// An event for no window: suggestions for the field, or a test's shortcut.
pub fn receive(event: EngineEvent, cx: &mut App) {
    match event {
        EngineEvent::OmniboxResults { query_id, items, .. } => {
            let Some(window) = cx.global::<Compact>().window else { return };
            let _ = window.update(cx, |field, _, cx| {
                if field.search.answer(&query_id, items) {
                    cx.notify();
                }
            });
        }
        EngineEvent::TestCompactField { .. } => toggle(cx),
        _ => {}
    }
}

/// Opens the field over the app in front, or closes it.
fn toggle(cx: &mut App) {
    if let Some(open) = cx.global::<Compact>().window
        && open.update(cx, |field, window, cx| field.close(window, cx)).is_ok()
    {
        return;
    }
    let wanted = merlin_macos::floating::pointer_display().map(DisplayId::from);
    let display = wanted.and_then(|id| cx.find_display(id)).or_else(|| cx.primary_display());
    let Some(display) = display else { return };
    let (screen, free) = (display.bounds().size, Frame::of(display.visible_bounds()));
    let screen = (f32::from(screen.width), f32::from(screen.height));
    let place = place(screen, free, token::LINE + shape().list(token::ROWS));
    let Frame { x, y, width, height } = place.window;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(pt(x), pt(y)), size(pt(width), pt(height))))),
        titlebar: None,
        kind: WindowKind::PopUp,
        display_id: Some(display.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| cx.new(|cx| CompactField::new(place, window, cx))) {
        Ok(window) => cx.global_mut::<Compact>().window = Some(window),
        Err(error) => log::error!("the compact window's field didn't open: {error:#}"),
    }
}

/// Calls the engine for no window in particular.
fn call(method: &str, arguments: &serde_json::Value) -> bool {
    let answer = AbiTransport.call("", method, &arguments.to_string());
    let answer = answer.ok().and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
    answer.is_some_and(|answer| answer["ok"] == true)
}

/// Its rows are the address field's.
fn shape() -> RowShape {
    RowShape::new(panel::ICON, token::TEXT, panel::ROW, TextVariant::Row)
}

struct CompactField {
    field: Entity<TextField>,
    search: CompactSearch,
    /// It has had the keyboard: once it loses it, it closes.
    active: bool,
    closing: bool,
    /// A browser window to borrow page icons from.
    icons: Option<Entity<WindowModel>>,
    place: Place,
    pane: Enlarge,
    /// The window it is becoming, and the one it was folded back from, whose
    /// bar still fades.
    page: Option<Page>,
    was: Option<Page>,
    /// It has made way for that one since.
    leaves: Option<Instant>,
    /// Has the keyboard while there is no field to type in.
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// The page's own window, behind the pane until there is something to see.
struct Page {
    made: Made,
    /// What it is called until the page says.
    called: SharedString,
    model: Option<Entity<WindowModel>>,
    since: Instant,
    _seen: Option<Subscription>,
}

impl CompactField {
    fn new(place: Place, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let words = "Search or enter an address";
        let field = cx.new(|cx| TextField::new(words, cx).with_label(words).handing_keys().on_glass());
        let windows: Vec<_> = cx.global::<Windows>().0.values().filter_map(|(_, view)| view.upgrade()).collect();
        let models = windows.iter().map(|view| view.read(cx).model.clone());
        let icons = models.into_iter().find(|model| model.read(cx).snapshot().is_some_and(|snapshot| !snapshot.private));
        let mut subscriptions = vec![
            cx.subscribe_in(&field, window, Self::on_event),
            cx.observe_window_activation(window, |this, window, cx| {
                // The page's window takes the keyboard as it is made, for a moment.
                let active = window.is_window_active();
                if this.active && !active && this.page.is_none() {
                    this.close(window, cx);
                }
                this.active |= active;
                cx.notify();
            }),
            cx.observe_window_appearance(window, |_, _, cx| crate::look::system_appearance_changed(cx)),
        ];
        subscriptions.extend(icons.as_ref().map(|model| cx.observe(model, |_, _, cx| cx.notify())));
        merlin_macos::floating::float_over_apps(window);
        window.focus(&field.focus_handle(cx), cx);
        Self {
            field,
            search: CompactSearch::default(),
            active: window.is_window_active(),
            closing: false,
            icons,
            place,
            pane: Enlarge::default(),
            page: None,
            was: None,
            leaves: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page.is_some() {
            self.make_way(window, cx);
        } else if !std::mem::replace(&mut self.closing, true) {
            self.ask("");
            cx.global_mut::<Compact>().window = None;
            window.remove_window();
        }
    }

    /// Asks Chromium what `text` could be. Nothing typed ends it.
    fn ask(&mut self, text: &str) {
        let ask = self.search.typed(text);
        call(
            method::WINDOWS_SUGGEST_COMPACT,
            &serde_json::json!({ "queryId": ask.query_id, "text": ask.text, "preventInline": ask.prevent_inline }),
        );
    }

    /// Opens `address` in a compact window, or says it can't be opened.
    fn open(&mut self, address: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(address) = address.filter(|_| self.page.is_none()) else { return };
        let Frame { x, y, width, height } = self.place.page;
        let place = merlin_macos::floating::on_screen(window, (x, y), (width, height));
        let open = || call(method::WINDOWS_OPEN_COMPACT, &serde_json::json!({ "text": address }));
        let (opened, made) = made_at(place, open);
        if !opened {
            self.field.update(cx, |field, cx| field.set_refused(true, cx));
            return;
        }
        let Some(made) = made.filter(|_| !theme(cx).reduce_motion) else { return self.close(window, cx) };
        made.set_seen(false);
        let (called, now) = (self.search.called(&address).into(), Instant::now());
        self.page = Some(Page { made, called, model: None, since: now, _seen: None });
        self.pane.open(now);
        window.focus(&self.focus, cx);
        // Escape is the pane's until the page shows.
        window.activate_window();
        cx.notify();
    }

    /// Folds the pane back into the field, with what was typed still there.
    fn fold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leaves.is_some() {
            return;
        }
        let Some(page) = self.page.take() else { return };
        page.made.set_seen(false);
        page.made.close();
        self.was = Some(page);
        self.pane.fold(Instant::now());
        window.activate_window();
        // The pane keeps the keyboard until the field is drawn again
        // (`render`): what isn't drawn hears no keys.
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Shows the page's own window, and goes. That one gets the keyboard from
    /// it, unless the person is in another app by now.
    fn make_way(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(page) = &self.page else { return };
        if self.leaves.is_some() {
            return;
        }
        self.leaves = Some(Instant::now());
        page.made.set_seen(true);
        if window.is_window_active() {
            page.made.bring_forward();
        }
        // The shortcut opens another field from now on.
        cx.global_mut::<Compact>().window = None;
        cx.notify();
    }

    /// Sees to the window behind the pane, which is `opening`.
    fn follow_page(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(page), None) = (&mut self.page, self.leaves) else { return };
        page.made.set_seen(opening.covers);
        let view = cx.global::<Windows>().0.get(&page.made.id).and_then(|(_, view)| view.upgrade());
        match (view, &page.model) {
            (Some(view), None) => {
                let model = view.read(cx).model.clone();
                page._seen = Some(cx.observe(&model, |_, _, cx| cx.notify()));
                page.model = Some(model);
            }
            // It has closed, or its page is a tab now.
            (None, Some(_)) => {
                self.page = None;
                let me = cx.entity();
                return window.defer(cx, move |window, cx| me.update(cx, |this, cx| this.close(window, cx)));
            }
            _ => {}
        }
        let tab = page.model.as_ref().and_then(|model| model.read(cx).active_tab().cloned());
        let shows = tab.is_some_and(|tab| !tab.loading || tab.surface.is_some());
        let waited = page.since.elapsed() >= motion::WAITS;
        let active = window.is_window_active();
        if opening.covers && (shows || waited || !active) {
            return self.make_way(window, cx);
        }
        // The window being made may get the keyboard after this one asked for it.
        if !active && page.made.has_keyboard() {
            window.activate_window();
        }
        window.request_animation_frame();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let escape = event.keystroke.key == "escape";
        let Some(page) = &self.page else {
            // Folding back: again, and it goes.
            if escape {
                cx.stop_propagation();
                self.close(window, cx);
            }
            return;
        };
        match event.keystroke.key.as_str() {
            _ if escape => self.fold(window, cx),
            "o" if event.keystroke.modifiers.platform => {
                if let Some(model) = page.model.clone() {
                    model.update(cx, |model, cx| model.tell(Request::WindowsOpenAsTab {}, cx));
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn on_event(&mut self, _: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Changed => {
                let text = self.field.read(cx).text().to_owned();
                self.field.update(cx, |field, cx| field.set_refused(false, cx));
                self.ask(&text);
                cx.notify();
            }
            FieldEvent::Key(key @ (FieldKey::Down | FieldKey::Up)) => {
                if self.search.step(if *key == FieldKey::Down { 1 } else { -1 }) {
                    cx.notify();
                }
            }
            FieldEvent::Submit | FieldEvent::Key(FieldKey::CommandReturn) => {
                let address = self.search.enter(self.field.read(cx).completion());
                self.open(address, window, cx);
            }
            FieldEvent::Cancel => self.close(window, cx),
            _ => {}
        }
    }

    /// What it lists now.
    fn listed(&self, window: &mut Window, cx: &mut App) -> Listed {
        let rows = search_rows(self.search.omnibox(), self.search.text());
        let waiting = rows.pending && !rows.items.is_empty();
        let stale = use_deadline("compact-waiting", waiting, true, duration::STALE_ROWS, window, cx);
        let selected = usize::try_from(rows.selected(stale)).ok();
        Listed { items: rows.items.to_vec(), typed: self.search.text().to_owned(), selected, pending: rows.pending, stale }
    }
}

impl Render for CompactField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opening = self.pane.at(Instant::now());
        self.follow_page(opening, window, cx);
        if self.page.is_none() && opening.typed && self.focus.is_focused(window) {
            window.focus(&self.field.focus_handle(cx), cx);
        }
        let gone = self.leaves.map(|since| (since.elapsed().as_secs_f64() / motion::PAGE.as_secs_f64()).min(1.0));
        if gone == Some(1.0) {
            window.defer(cx, |window, _| window.remove_window());
        }
        if opening.moving || gone.is_some() {
            window.request_animation_frame();
        }
        let plain = theme(cx);
        if let Some(rest) = self.search.completion().map(str::to_owned) {
            self.field.update(cx, |field, _| field.set_completion(&rest));
        }
        let listed = self.listed(window, cx);
        let around = Around { shape: shape(), room: f32::MAX, leaving: false };
        let list = PanelList::new(listed, Some(&around), window, cx);
        let theme = address_theme(&theme(cx));
        let ink = theme.colors.get(Role::IconSecondary);
        let icons = self.icons.clone();
        let lead = list.lead(icons.as_ref(), (panel::LEAD, ink), window, cx);
        let me = cx.weak_entity();
        let open = move |&(index, _): &(usize, bool), window: &mut Window, cx: &mut App| {
            let _ = me.update(cx, |this, cx| this.open(this.search.row(index), window, cx));
        };
        let rows = list.rows(icons.as_ref(), shape(), (panel::GLYPH, ink), open, window, cx);
        let (fade, _, scale) = presence::POPUP.style(popup_progress("compact-field", true, window, cx).unwrap_or(0.0), false);
        let line = div()
            .h(pt(token::LINE))
            .flex()
            .flex_row()
            .items_center()
            .child(div().w(pt(token::TEXT)).pl(pt(panel::ICON - panel::LEAD / 2.0)).flex_none().child(lead))
            .child(div().flex_1().min_w_0().overflow_hidden().type_style(TextVariant::Input).child(self.field.clone()))
            .child(div().w(pt(panel::END)).flex_none());
        let (left, top) = self.place.field;
        let field = Room { frame: Frame::new(left, top, token::WIDTH, token::LINE + list.height), round: panel::RADIUS };
        let corners = if merlin_macos::system::liquid_glass() { token::PAGE_ROUND } else { token::PAGE_ROUND_BEFORE };
        let window_is = Room { frame: self.place.page, round: corners };
        let Room { frame: at, round } = opening.room(field, window_is);
        // What is in it keeps its width, in the middle of it, as it grows.
        let across = |width: f32| (at.width - width) / 2.0;
        let typed = (opening.words > 0.0).then(|| {
            div()
                .absolute()
                .left(pt(across(token::WIDTH)))
                .top_0()
                .w(pt(token::WIDTH))
                .h(pt(token::LINE + list.height))
                .opacity(opening.words)
                .child(line)
                .when(!rows.is_empty(), |sheet| {
                    sheet.child(row_list("compact-rows", (list.height, &list.scroll, &list.highlight), rows, &theme))
                })
        });
        let out = opening.tall.clamp(0.0, 1.0);
        let ground = (out > 0.0).then(|| {
            let ground = div().absolute().inset_0().rounded(pt(round)).fill(Role::ContentBackground, &plain);
            ground.opacity((out / motion::SOLID_BY).min(1.0))
        });
        if !opening.moving {
            self.was = None;
        }
        let page = self.page.as_ref().or(self.was.as_ref());
        let called = page.map_or_else(SharedString::default, |page| page.called.clone());
        let page = page.and_then(|page| page.model.clone());
        let bar = (opening.bar > 0.0).then(|| {
            let close = IconButton::new("compact-close", "Close", "xmark").size(IconButtonSize::Small);
            let close = close.on_click(cx.listener(|this, _, window, cx| this.fold(window, cx)));
            let bar = div()
                .absolute()
                .left(pt(across(self.place.page.width)))
                .top_0()
                .w(pt(self.place.page.width))
                .h(pt(geometry::TITLEBAR))
                .child(bar(page.as_ref(), &called, window, cx))
                .child(div().absolute().left(pt(space::SM)).top_0().bottom_0().flex().items_center().child(close));
            let bar =
                div().absolute().inset_0().opacity(opening.bar).child(bar_ground(round, &plain).absolute().top_0()).child(bar);
            ThemeScope::new((*plain).clone(), bar)
        });
        // The real window has a shadow of its own.
        let shade =
            use_tween("compact-shade", if opening.covers { 0.0 } else { 1.0 }, duration::FAST, curve::LINEAR, false, window, cx);
        let sheet = div()
            .id("compact-field")
            .role(gpui::Role::Dialog)
            .aria_label("New compact window")
            .absolute()
            .left(pt(at.x))
            .top(pt(at.y))
            .w(pt(at.width))
            .h(pt(at.height))
            .occlude()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .opacity(fade as f32 * (1.0 - gone.unwrap_or(0.0) as f32))
            .scale(scale as f32)
            .child(PopoverSurface::new().role(GlassRole::Command).elevation(Elevation::Menu).radius(round).shade(shade as f32))
            .children(ground)
            .child(div().absolute().inset_0().overflow_hidden().children(typed).children(bar));
        // A press beside it closes it, as one in another app does.
        div()
            .id("compact-around")
            .relative()
            .size_full()
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .child(ThemeScope::new(theme, sheet))
    }
}

/// What is behind a compact window's bar, with the corners of the pane it is
/// at the top of.
pub fn bar_ground(round: f32, theme: &Theme) -> gpui::Div {
    div()
        .w_full()
        .h(pt(geometry::TITLEBAR))
        .rounded_t(pt(round))
        .fill(Role::TitlebarBackground, theme)
        .border_b(pt(geometry::HAIRLINE))
        .border_color(color(theme.colors.get(Role::ToolbarDivider)))
}

/// A compact window's bar: the site's icon, or the tiles while its page comes,
/// what the page is called and whose it is. Before there is a page it is
/// `called` what was typed.
pub fn bar(model: Option<&Entity<WindowModel>>, called: &SharedString, window: &mut Window, cx: &mut App) -> gpui::Div {
    let theme = theme(cx);
    let tab = model.and_then(|model| model.read(cx).active_tab().cloned());
    let loading = tab.as_ref().is_none_or(|tab| tab.loading);
    let badge = security_badge(tab.as_ref().and_then(|tab| tab.security));
    let host = tab.as_ref().map_or_else(String::new, |tab| {
        left_to_right(&address_parts(&tab.url, tab.display_url.as_deref(), tab.display_host.as_deref()).host)
    });
    let title: SharedString = match &tab {
        Some(tab) if called.is_empty() || !loading => tab_title(tab, &host).into(),
        _ => called.clone(),
    };
    // A site's icon never stands in for a warning.
    let (warns, tone) = match badge.tone {
        BadgeTone::SiteSecure => (false, Role::SiteSecure),
        BadgeTone::SiteInsecure => (true, Role::SiteInsecure),
        BadgeTone::Danger => (true, Role::Danger),
    };
    let site = {
        let (icon, tab, theme) = (model.cloned(), tab.clone(), theme.clone());
        let mark = move |window: &mut Window, cx: &mut App| match (icon, tab) {
            (Some(model), Some(tab)) if !warns => crate::actions::tab_icon(&model, &tab, cx).into_any_element(),
            _ => merlin_ui::icon::icon(badge.icon, tone, IconSize::Small, IconWeight::Medium, &theme, window, cx)
                .into_any_element(),
        };
        let art = tiles_then("popup-site-mark", loading, TilesSize::Small, mark, window, cx);
        let button = IconButton::new("popup-site", format!("{}. Show site information", badge.label), badge.icon);
        let button = button.size(IconButtonSize::Small).tone(tone).art(art).disabled(model.is_none());
        let model = model.cloned();
        button.on_click(move |_, _, cx| {
            if let Some(model) = &model {
                model.update(cx, |model, cx| {
                    model.run(Call::SiteInfo {}, cx);
                });
            }
        })
    };
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(pt(space::SM))
        .overflow_hidden()
        .whitespace_nowrap()
        .child(
            text(title.clone(), TextVariant::Label, None, &theme)
                .weight(Weight::Semibold)
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis(),
        )
        .when(!host.is_empty() && *host != *title, |words| {
            words.child(text(host, TextVariant::Label, Some(Role::TextSecondary), &theme).flex_none())
        });
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .gap(pt(space::XS))
        .pr(pt(space::SM))
        .child(div().w(pt(geometry::SIDEBAR_COLLAPSED_INSET)).flex_none())
        .child(site)
        .child(words)
        .children(model.filter(|_| tab.is_some()).map(|model| open_in_merlin(model, window)))
}

/// "Open in Merlin", at the end of a compact window's title bar.
pub fn open_in_merlin(model: &Entity<WindowModel>, window: &Window) -> AnyElement {
    let words = "Open in Merlin";
    let model = model.clone();
    let act = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
        model.update(cx, |model, cx| model.tell(Request::WindowsOpenAsTab {}, cx));
    };
    if f32::from(window.viewport_size().width) < token::ROOM_FOR_WORDS {
        let button = IconButton::new("popup-open", words, "arrow.up.forward.square").size(IconButtonSize::Small);
        return button.tip(Some(TooltipSpec::new(words).keys(["⌘", "O"]))).on_click(act).into_any_element();
    }
    let button = Button::new("popup-open", words).icon("arrow.up.forward.square").key("⌘O");
    button.size(ButtonSize::Small).variant(ButtonVariant::Secondary).on_click(act).into_any_element()
}

/// A shortcut being chosen in Settings.
#[derive(Default)]
pub struct Recording {
    recorder: Option<Recorder>,
    /// Why the last keys can't be it.
    said: Option<&'static str>,
    /// What its keycaps show.
    typing: Typing,
}

const USUAL: &str = "A small window for one page, over what you are doing. Works while Merlin is running.";
const TOO_FEW: &str = "Hold two of ⌃ ⌥ ⇧ ⌘, with ⌃ or ⌘ among them.";
const TAKEN: &str = "Another app has that shortcut. Choose a different one.";

/// Ends choosing one, with something to say about it or nothing.
pub fn stop_recording(data: &Data, said: Option<&'static str>, cx: &mut App) {
    let was = data.update(cx, |data, cx| {
        data.shortcut.said = said;
        cx.notify();
        data.shortcut.recorder.take().is_some()
    });
    if was {
        cx.global_mut::<Compact>().choosing = false;
        follow(cx);
    }
}

fn record(data: &Data, cx: &mut App) {
    // The one there is now can be pressed again.
    cx.global_mut::<Compact>().choosing = true;
    follow(cx);
    let hearing = data.clone();
    let recorder = Recorder::new(move |what| {
        let data = hearing.clone();
        gpui_app::later(move |cx| heard(&data, what, cx));
    });
    data.update(cx, |data, cx| {
        let count = data.shortcut.typing.count;
        data.shortcut = Recording { recorder, said: None, typing: Typing { count, ..Typing::default() } };
        cx.notify();
    });
}

pub(crate) fn heard(data: &Data, what: Heard, cx: &mut App) {
    if data.read(cx).shortcut.recorder.is_none() {
        return;
    }
    let (Heard::Held(keys) | Heard::Typed(keys, _)) = &what;
    let held = Held { control: keys.control, option: keys.option, shift: keys.shift, command: keys.command };
    data.update(cx, |data, cx| {
        data.shortcut.typing.held = held;
        cx.notify();
    });
    let Heard::Typed(Keys { code, .. }, typed) = what else { return };
    const ESCAPE: u16 = 53;
    const DELETE: u16 = 51;
    if held == Held::default() && matches!(code, ESCAPE | DELETE) {
        stop_recording(data, None, cx);
        if code == DELETE {
            forget(cx);
        }
        return;
    }
    let key = HotKey::new(held, code, &typed);
    let name = key.name.clone().into();
    let answer = match key.fits() {
        false => Answer::TooFew,
        true if take(key, cx) => Answer::Chosen,
        true => Answer::Taken,
    };
    data.update(cx, |data, cx| {
        data.shortcut.said = match answer {
            Answer::Chosen => None,
            Answer::TooFew => Some(TOO_FEW),
            Answer::Taken => Some(TAKEN),
        };
        data.shortcut.typing.last = Some((name, answer));
        data.shortcut.typing.count += 1;
        cx.notify();
    });
    if answer == Answer::Chosen {
        stop_recording(data, None, cx);
    }
}

/// Saves `key`, unless macOS won't give it. Then another can be typed.
fn take(key: HotKey, cx: &mut App) -> bool {
    let before = crate::prefs::get(cx).compact_key.clone();
    crate::prefs::set(cx, SimpleKey::compact_key, |prefs| prefs.compact_key = Some(key));
    cx.global_mut::<Compact>().choosing = false;
    follow(cx);
    let given = !cx.global::<Compact>().refused;
    if !given {
        crate::prefs::set(cx, SimpleKey::compact_key, |prefs| prefs.compact_key = before);
        cx.global_mut::<Compact>().choosing = true;
        follow(cx);
    }
    given
}

/// There is no shortcut from now on.
fn forget(cx: &mut App) {
    crate::prefs::set(cx, SimpleKey::compact_key, |prefs| prefs.compact_key = None);
}

/// Settings › General: the shortcut.
pub fn group(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> AnyElement {
    let title = "Open a compact window from any app";
    let theme = theme(cx).settings();
    let (recording, said, mut typing) = {
        let shortcut = &pane.data.read(cx).shortcut;
        (shortcut.recorder.is_some(), shortcut.said, shortcut.typing.clone())
    };
    // Another app hears the keys come up.
    if !window.is_window_active() {
        typing.held = Held::default();
    }
    let caps = use_keycaps("settings-compact-keys", recording, &typing, theme.reduce_motion, window, cx);
    let waits = recording || caps.stays();
    let key = prefs.compact_key.as_ref();
    let words: SharedString = match key {
        _ if waits => "Type a shortcut".into(),
        Some(key) => key.written().into(),
        None => "Record Shortcut".into(),
    };
    let signs = key.filter(|_| !waits).map(HotKey::caps).unwrap_or_default();
    let refused = cx.global::<Compact>().refused;
    let detail = said.or(recording.then_some("Escape keeps it as it was.")).or(refused.then_some(TAKEN)).unwrap_or(USUAL);
    let (data, clear) = (pane.data.clone(), pane.data.clone());
    let size = ButtonSize::Small;
    let (face, wide) = caps.face("settings-compact-key-face", &words, &signs, size, &theme, window, cx);
    let button = Button::new("settings-compact-key", words).size(size).face(face, wide).on_click(move |_, _, cx| {
        if data.read(cx).shortcut.recorder.is_some() { stop_recording(&data, None, cx) } else { record(&data, cx) }
    });
    let removable = key.is_some() && !waits && caps.landed();
    let shown = use_hover_fade("settings-compact-key-removable", removable, theme.reduce_motion, window, cx) as f32;
    let remove = removable.then(|| {
        let remove = IconButton::new("settings-compact-key-remove", "Remove the Shortcut", "xmark")
            .size(IconButtonSize::Small)
            .tip(Some(TooltipSpec::new("Remove the Shortcut")))
            .on_click(move |_, _, cx| {
                stop_recording(&clear, None, cx);
                forget(cx);
            });
        div().opacity(shown).child(remove)
    });
    // Before the button, which then stays where the signs fly to.
    let control = div().flex().flex_row().items_center().gap(pt(space::XS)).children(remove).child(button);
    let line = sentence("settings-compact-says", detail, USUAL, &theme, window, cx);
    // Why the keys can't be it is read aloud, as the other reasons are.
    let line = div().id("settings-compact-said").child(line);
    let line = if said.is_some() { line.role(gpui::Role::Status).aria_label(detail) } else { line };
    let row = FormRow::new(row_id(title), title).lit(pane.lit(title)).says(line).control(control);
    let row = div().relative().child(row).children(caps.row(&theme)).children(caps.flight(&signs, size, &theme));
    pane.group("compact", Some("Compact window"), None, vec![row.into_any_element()], window, cx)
}
