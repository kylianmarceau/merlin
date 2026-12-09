//! One browser window's interface (phase 1 spike: a tab list, a toolbar with
//! an address field, and the page).
//!
//! Chromium owns the tabs; this draws the latest snapshot and sends calls.
//! The active page is a native view GPUI shows beneath its content, in a
//! holder whose place the page slot reports: `attach_page` puts the page
//! inside it, and Chromium swaps pages in that same holder on a tab switch
//! (`RevealActivePage`) before the interface redraws.

use std::sync::Arc;

use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, MouseButton, NativeView,
    ParentElement, Render, SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder, px, rgb, rgba,
};
use merlin_macos::page::PageHolder;
use merlin_protocol::events::ThrowSite;
use merlin_protocol::vocabulary::ShellReport;
use merlin_protocol::vocabulary::method;
use merlin_protocol::{EngineEvent, Snapshot, Tab};
use merlin_ui::field::{FieldEvent, TextField};
use serde_json::json;

pub struct BrowserWindow {
    window_id: String,
    snapshot: Option<Snapshot>,
    holder: PageHolder,
    page: Option<NativeView>,
    /// The tab whose page is in the holder.
    attached: Option<String>,
    address: Entity<TextField>,
    editing: bool,
    drew_once: bool,
    /// `shell.report` "ready" was sent: a snapshot has been drawn.
    reported_ready: bool,
    /// Drawing panicked; the window shows its error boundary.
    failure: Option<Failure>,
    /// `test.shell throwInRender`: panic while drawing, once.
    fail_in_render: bool,
    _subscriptions: Vec<Subscription>,
}

/// Why a window's interface stopped, for its boundary and diagnostics.
#[derive(Clone, Debug)]
pub struct Failure {
    message: String,
    location: Option<String>,
    at_ms: u64,
    copied: bool,
}

impl BrowserWindow {
    pub fn new(window_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let holder = PageHolder::new();
        let page = match holder.native_view(window, cx) {
            Ok(page) => Some(page),
            Err(error) => {
                log::error!("pages can't be shown in this window: {error:#}");
                None
            }
        };
        let address = cx.new(|cx| TextField::new("Search or enter address", cx));
        let subscriptions = vec![
            cx.subscribe_in(&address, window, Self::on_address_event),
            cx.observe_window_activation(window, |_, window, cx| {
                if !window.is_window_active() {
                    merlin_ui::dismiss::blur(window, cx);
                }
                cx.notify();
            }),
            cx.observe_window_appearance(window, |_, _, cx| crate::look::system_appearance_changed(cx)),
        ];
        let mut this = Self {
            window_id,
            snapshot: None,
            holder,
            page,
            attached: None,
            address,
            editing: false,
            drew_once: false,
            reported_ready: false,
            failure: None,
            fail_in_render: false,
            _subscriptions: subscriptions,
        };
        this.read_snapshot(window, cx);
        this.focus_page(window, cx);
        this
    }

    /// Rebuilds the interface from Chromium's latest snapshot (the ABI's
    /// `reload`, and "Reload Interface"). The pages carry on.
    pub fn rebuild(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.failure = None;
        self.fail_in_render = false;
        self.reported_ready = false;
        self.snapshot = None;
        self.read_snapshot(window, cx);
        cx.notify();
    }

    fn read_snapshot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(answer) = self.call(method::WINDOW_SNAPSHOT, json!({})) else {
            return;
        };
        match serde_json::from_str::<Snapshot>(&answer) {
            Ok(snapshot) => self.apply_snapshot(snapshot, window, cx),
            Err(error) => log::error!("window.snapshot didn't parse: {error}"),
        }
    }

    pub fn handle_event(&mut self, event: EngineEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            EngineEvent::Snapshot { snapshot } => self.apply_snapshot(*snapshot, window, cx),
            EngineEvent::AddressFocus { .. } => self.edit_address(window, cx),
            EngineEvent::TestThrow { r#where, .. } => match r#where {
                ThrowSite::Render => {
                    self.fail_in_render = true;
                    cx.notify();
                }
                ThrowSite::Timer => crate::gpui_app::later(|_| panic!("test.shell: an uncaught error from a timer")),
            },
            EngineEvent::AddressRevert { .. } => {
                self.editing = false;
                self.focus_page(window, cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(current) = &self.snapshot
            && current.session == snapshot.session
            && snapshot.revision <= current.revision
        {
            return;
        }
        crate::look::set_appearance(snapshot.appearance, cx);
        self.snapshot = Some(snapshot);
        self.sync_page(window, cx);
        cx.notify();
    }

    fn active_tab(&self) -> Option<&Arc<Tab>> {
        self.snapshot.as_ref()?.active_tab()
    }

    /// Puts the active tab's page in the holder.
    fn sync_page(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        let active =
            self.active_tab().filter(|tab| tab.start != Some(true) && tab.crashed != Some(true)).map(|tab| tab.id.clone());
        if active == self.attached {
            return;
        }
        let Some(engine) = merlin_abi::engine() else {
            return;
        };
        if !self.holder.in_window() {
            return;
        }
        if let Some(old) = self.attached.take() {
            engine.detach_page(&self.window_id, &old, self.holder.raw());
        }
        if let Some(tab) = active
            && engine.attach_page(&self.window_id, &tab, self.holder.raw()).is_some()
        {
            self.attached = Some(tab);
        }
    }

    fn call(&self, method: &str, args: serde_json::Value) -> Option<String> {
        let engine = merlin_abi::engine()?;
        match engine.call(&self.window_id, method, &args.to_string()) {
            Ok(answer) => Some(answer),
            Err(error) => {
                log::error!("{method}: {error}");
                None
            }
        }
    }

    /// Gives the keyboard back to the page: GPUI's focus first, which moves
    /// AppKit's first responder, then Chromium's own focus.
    fn focus_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = &self.page {
            window.focus(&page.focus_handle(cx), cx);
        }
        self.call(method::PAGE_FOCUS, json!({}));
    }

    fn edit_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.active_tab().map(|tab| tab.url.clone()).unwrap_or_default();
        self.address.update(cx, |field, cx| field.set_text(text, cx));
        self.editing = true;
        window.focus(&self.address.focus_handle(cx), cx);
        cx.notify();
    }

    fn on_address_event(&mut self, field: &Entity<TextField>, event: &FieldEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            FieldEvent::Submit => {
                let text = field.read(cx).text().trim().to_owned();
                let tab = self.active_tab().map(|tab| tab.id.clone());
                self.editing = false;
                if let (Some(tab), false) = (tab, text.is_empty()) {
                    self.call(method::NAVIGATION_OPEN, json!({ "tabId": tab, "text": text }));
                }
                self.focus_page(window, cx);
            }
            FieldEvent::Cancel => {
                self.editing = false;
                self.focus_page(window, cx);
            }
            FieldEvent::Changed | FieldEvent::Key(_) | FieldEvent::Focused | FieldEvent::Blurred => {}
        }
        cx.notify();
    }

    fn render_tab(&self, tab: &Arc<Tab>, active: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = tab.id.clone();
        let title: SharedString = if tab.title.is_empty() { tab.url.clone().into() } else { tab.title.clone().into() };
        div()
            .id(SharedString::from(format!("tab-{}", tab.id)))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .text_size(px(13.))
            .text_color(rgb(0x1d1d1f))
            .when(active, |row| row.bg(rgba(0x0000_0014)))
            .hover(|row| row.bg(rgba(0x0000_000c)))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(title)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, _| {
                    this.call(method::TABS_ACTIVATE, json!({ "tabId": id }));
                }),
            )
            .into_any_element()
    }
}

impl Focusable for BrowserWindow {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.address.focus_handle(cx)
    }
}

impl BrowserWindow {
    /// Drawing panicked: show the boundary and tell Chromium, which logs it.
    pub fn fail(&mut self, message: String, location: Option<String>, _window: &mut Window, cx: &mut Context<Self>) {
        log::error!("Merlin's interface failed in window {}: {message}", self.window_id);
        let mut report = json!({ "state": ShellReport::Failed.as_str(), "message": truncate(&message, 4096) });
        if let Some(location) = &location {
            report["stack"] = json!(truncate(location, 32 * 1024));
        }
        self.call(method::SHELL_REPORT, report);
        self.failure = Some(Failure { message, location, at_ms: crate::recovery::now_ms(), copied: false });
        cx.notify();
    }

    fn copy_diagnostics(&mut self, cx: &mut Context<Self>) {
        let Some(failure) = self.failure.as_mut() else { return };
        let text = merlin_state::recovery::interface_diagnostics(
            &self.window_id,
            merlin_macos::system::release_version().as_deref(),
            &failure.message,
            failure.at_ms,
            failure.location.as_deref(),
        );
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        failure.copied = true;
        cx.notify();
    }

    /// What a window shows when its interface failed (`InterfaceBoundary.tsx`):
    /// the tabs are still open in Chromium, so it offers to start the
    /// interface again, and to copy what went wrong.
    fn render_boundary(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        use merlin_theme::Role;
        use merlin_theme::tokens::geometry;
        use merlin_ui::button::{Button, ButtonVariant};
        use merlin_ui::style::{Space, TextVariant, Tokens, pt, text, theme};
        let theme = theme(cx);
        let copied = self.failure.as_ref().is_some_and(|f| f.copied);
        let actions = div()
            .flex()
            .flex_row()
            .gap_t(Space::Sm)
            .pad_top(Space::Sm)
            .child(
                Button::new("copy-diagnostics", "Copy Diagnostics")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_diagnostics(cx))),
            )
            .child(
                Button::new("reload-interface", "Reload Interface")
                    .variant(ButtonVariant::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.rebuild(window, cx))),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .fill(Role::WindowBackground, &theme)
            .child(merlin_ui::gesture::drag_region("boundary-drag").w_full().h(pt(geometry::TOOLBAR)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(merlin_ui::feedback::empty_state(
                        "exclamationmark.triangle",
                        "This window\u{2019}s interface stopped working",
                        Some("Your tabs are still open. Reload the interface to get them back.".into()),
                        Some(actions.into_any_element()),
                        window,
                        cx,
                    ))
                    .when(copied, |area| {
                        area.child(text(
                            "Copied. Nothing from your pages is included.",
                            TextVariant::Caption,
                            Some(Role::TextSecondary),
                            &theme,
                        ))
                    }),
            )
            .into_any_element()
    }

    /// Tells Chromium the interface has drawn its first snapshot.
    fn report_ready(&mut self, window: &mut Window) {
        if self.reported_ready || self.snapshot.is_none() {
            return;
        }
        self.reported_ready = true;
        let window_id = self.window_id.clone();
        window.on_next_frame(move |_, _| {
            if let Some(engine) = merlin_abi::engine() {
                let args = json!({ "state": ShellReport::Ready.as_str() }).to_string();
                if let Err(error) = engine.call(&window_id, method::SHELL_REPORT, &args) {
                    log::warn!("shell.report: {error}");
                }
            }
        });
    }
}

fn truncate(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

impl Render for BrowserWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.failure.is_none() {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.render_content(window, cx))) {
                Ok(content) => {
                    self.report_ready(window);
                    return merlin_ui::dismiss::window_root(content, window, cx).into_any_element();
                }
                Err(payload) => {
                    let message = merlin_macos::input::panic_message(payload.as_ref());
                    self.fail(message, crate::recovery::last_location(), window, cx);
                }
            }
        }
        self.render_boundary(window, cx)
    }
}

impl BrowserWindow {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.fail_in_render {
            self.fail_in_render = false;
            panic!("test.shell: a failure while drawing");
        }
        if !self.drew_once {
            self.drew_once = true;
            let window_id = self.window_id.clone();
            window.on_next_frame(move |_, _| {
                crate::trace::mark("content-appeared");
                crate::host::content_appeared(&window_id);
            });
        }
        let snapshot = self.snapshot.as_ref();
        let active = snapshot.and_then(|s| s.active_tab_id.clone());
        let tabs: Vec<_> = snapshot.map(|s| s.tabs.to_vec()).unwrap_or_default();
        let shown_url: SharedString =
            self.active_tab().map(|tab| tab.display_url.clone().unwrap_or_else(|| tab.url.clone())).unwrap_or_default().into();
        let new_tab = cx.listener(|this, _, _, _| {
            this.call(method::TABS_CREATE, json!({}));
        });
        let edit = cx.listener(|this, _, window, cx| this.edit_address(window, cx));
        let rows: Vec<_> = tabs
            .iter()
            .map(|tab| {
                let is_active = active.as_deref() == Some(tab.id.as_str());
                self.render_tab(tab, is_active, cx)
            })
            .collect();

        let content = div()
            .size_full()
            .flex()
            .flex_row()
            .child(
                div()
                    .w(px(240.))
                    .h_full()
                    .pt(px(44.))
                    .px(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .bg(rgb(0xf2f2f4))
                    .children(rows)
                    .child(
                        div()
                            .id("new-tab")
                            .px(px(10.))
                            .py(px(6.))
                            .text_size(px(13.))
                            .text_color(rgb(0x6e6e73))
                            .child("+ New Tab")
                            .on_mouse_down(MouseButton::Left, new_tab),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(
                        div().h(px(44.)).px(px(12.)).flex().items_center().bg(rgb(0xf2f2f4)).child(
                            div()
                                .id("address")
                                .flex_1()
                                .h(px(30.))
                                .px(px(10.))
                                .flex()
                                .items_center()
                                .rounded(px(8.))
                                .bg(rgb(0xffffff))
                                .text_size(px(13.))
                                .text_color(rgb(0x1d1d1f))
                                .map(|field| {
                                    if self.editing {
                                        field.child(self.address.clone())
                                    } else {
                                        field.child(shown_url).on_mouse_down(MouseButton::Left, edit)
                                    }
                                }),
                        ),
                    )
                    .child(div().flex_1().w_full().bg(rgb(0xffffff)).when_some(self.page.clone(), |slot, page| slot.child(page))),
            );
        content.into_any_element()
    }
}
