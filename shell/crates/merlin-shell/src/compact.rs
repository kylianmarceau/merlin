//! A compact window from any app: a shortcut chosen in Settings opens a field
//! over whatever is in front, and Return opens the page in a small window of
//! its own. "Open in Merlin" there moves it to a tab.

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, DisplayId, Entity, Focusable, Global, Render, Subscription, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, point, prelude::*, size,
};
use merlin_macos::hot_key::{self, Keys, Recorder};
use merlin_protocol::vocabulary::method;
use merlin_protocol::{EngineEvent, Request, Transport};
use merlin_state::compact_search::CompactSearch;
use merlin_state::hot_key::{Held, HotKey};
use merlin_state::omnibox::search_rows;
use merlin_state::prefs::{ShellPrefs, SimpleKey};
use merlin_theme::Role;
use merlin_theme::chrome::{GlassRole, address_theme};
use merlin_theme::motion::{duration, presence};
use merlin_theme::tokens::{address_panel as panel, compact_field as token, space};
use merlin_ui::address_panel::{RowShape, row_list};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::field::{FieldEvent, FieldKey, TextField};
use merlin_ui::motion::use_deadline;
use merlin_ui::overlay::{FormRow, popup_progress};
use merlin_ui::style::{TextVariant, ThemeScope, Tokens, pt, theme};
use merlin_ui::surface::{Elevation, PopoverSurface};
use merlin_ui::tooltip::TooltipSpec;

use crate::engine::AbiTransport;
use crate::gpui_app::{self, Windows};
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
    let shape = shape();
    let extent = size(pt(token::WIDTH + 2.0 * token::ROUND), pt(token::LINE + shape.list(token::ROWS) + 2.0 * token::ROUND));
    let wanted = merlin_macos::floating::pointer_display().map(DisplayId::from);
    let display = wanted.and_then(|id| cx.find_display(id)).or_else(|| cx.primary_display());
    let Some(display) = display else { return };
    let screen = display.bounds().size;
    let at = point((screen.width - extent.width) / 2.0, screen.height * token::DOWN - pt(token::ROUND));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(at, extent))),
        titlebar: None,
        kind: WindowKind::PopUp,
        display_id: Some(display.id()),
        window_background: WindowBackgroundAppearance::Transparent,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| cx.new(|cx| CompactField::new(window, cx))) {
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
    _subscriptions: Vec<Subscription>,
}

impl CompactField {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let words = "Search or enter an address";
        let field = cx.new(|cx| TextField::new(words, cx).with_label(words).handing_keys().on_glass());
        let windows: Vec<_> = cx.global::<Windows>().0.values().filter_map(|(_, view)| view.upgrade()).collect();
        let models = windows.iter().map(|view| view.read(cx).model.clone());
        let icons = models.into_iter().find(|model| model.read(cx).snapshot().is_some_and(|snapshot| !snapshot.private));
        let mut subscriptions = vec![
            cx.subscribe_in(&field, window, Self::on_event),
            cx.observe_window_activation(window, |this, window, cx| {
                let active = window.is_window_active();
                if this.active && !active {
                    this.close(window, cx);
                }
                this.active |= active;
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
            _subscriptions: subscriptions,
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.closing, true) {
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
        let Some(address) = address else { return };
        if call(method::WINDOWS_OPEN_COMPACT, &serde_json::json!({ "text": address })) {
            self.close(window, cx);
        } else {
            self.field.update(cx, |field, cx| field.set_refused(true, cx));
        }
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
        Listed { items: rows.items.to_vec(), selected, pending: rows.pending, stale }
    }
}

impl Render for CompactField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        let sheet = div()
            .id("compact-field")
            .role(gpui::Role::Dialog)
            .aria_label("New compact window")
            .absolute()
            .left(pt(token::ROUND))
            .top(pt(token::ROUND))
            .w(pt(token::WIDTH))
            .h(pt(token::LINE + list.height))
            .occlude()
            .opacity(fade as f32)
            .scale(scale as f32)
            .child(PopoverSurface::new().role(GlassRole::Command).elevation(Elevation::Menu).radius(panel::RADIUS))
            .child(div().absolute().inset_0().overflow_hidden().child(line).when(!rows.is_empty(), |sheet| {
                sheet.child(row_list("compact-rows", (list.height, &list.scroll, &list.highlight), rows, &theme))
            }));
        // A press beside it closes it, as one in another app does.
        div()
            .id("compact-around")
            .relative()
            .size_full()
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .child(ThemeScope::new(theme, sheet))
    }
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
}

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
    let recorder = Recorder::new(move |keys, typed| {
        let data = hearing.clone();
        gpui_app::later(move |cx| heard(&data, keys, &typed, cx));
    });
    data.update(cx, |data, cx| {
        data.shortcut = Recording { recorder, said: None };
        cx.notify();
    });
}

fn heard(data: &Data, keys: Keys, typed: &str, cx: &mut App) {
    if data.read(cx).shortcut.recorder.is_none() {
        return;
    }
    let held = Held { control: keys.control, option: keys.option, shift: keys.shift, command: keys.command };
    const ESCAPE: u16 = 53;
    const DELETE: u16 = 51;
    match keys.code {
        ESCAPE if held == Held::default() => stop_recording(data, None, cx),
        DELETE if held == Held::default() => choose(data, None, cx),
        code => {
            let key = HotKey::new(held, code, typed);
            if key.fits() {
                return choose(data, Some(key), cx);
            }
            data.update(cx, |data, cx| {
                data.shortcut.said = Some(TOO_FEW);
                cx.notify();
            });
        }
    }
}

/// Saves `key`, unless macOS won't give it.
fn choose(data: &Data, key: Option<HotKey>, cx: &mut App) {
    let before = crate::prefs::get(cx).compact_key.clone();
    crate::prefs::set(cx, SimpleKey::compact_key, |prefs| prefs.compact_key = key);
    stop_recording(data, None, cx);
    follow(cx);
    if cx.global::<Compact>().refused {
        crate::prefs::set(cx, SimpleKey::compact_key, |prefs| prefs.compact_key = before);
        stop_recording(data, Some(TAKEN), cx);
    }
}

/// Settings › General: the shortcut.
pub fn group(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> AnyElement {
    let title = "Open a compact window from any app";
    let (recording, said) = {
        let shortcut = &pane.data.read(cx).shortcut;
        (shortcut.recorder.is_some(), shortcut.said)
    };
    let key = prefs.compact_key.as_ref();
    let words = match key {
        _ if recording => "Type a shortcut".to_owned(),
        Some(key) => key.written(),
        None => "Record Shortcut".to_owned(),
    };
    let refused = cx.global::<Compact>().refused;
    let detail = said
        .or(recording.then_some("Escape keeps it as it was."))
        .or(refused.then_some(TAKEN))
        .unwrap_or("A small window for one page, over what you are doing. Works while Merlin is running.");
    let (data, clear) = (pane.data.clone(), pane.data.clone());
    let button = Button::new("settings-compact-key", words).size(ButtonSize::Small).on_click(move |_, _, cx| {
        if data.read(cx).shortcut.recorder.is_some() { stop_recording(&data, None, cx) } else { record(&data, cx) }
    });
    let remove = (key.is_some() && !recording).then(|| {
        IconButton::new("settings-compact-key-remove", "Remove the Shortcut", "xmark")
            .size(IconButtonSize::Small)
            .tip(Some(TooltipSpec::new("Remove the Shortcut")))
            .on_click(move |_, _, cx| choose(&clear, None, cx))
    });
    let control = div().flex().flex_row().items_center().gap(pt(space::XS)).child(button).children(remove);
    let row = FormRow::new(row_id(title), title).lit(pane.lit(title)).detail(detail).control(control);
    pane.group("compact", Some("Compact window"), None, vec![row.into_any_element()], window, cx)
}
