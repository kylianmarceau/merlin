//! Extensions (`extensions/ExtensionsPopover.tsx`,
//! `ExtensionPopupView.tsx`): the extensions for this page, to run one or
//! switch it off, and an extension's own popup page in place under its
//! button.

use std::time::Instant;

use gpui::{AnyElement, App, Entity, NativeView, Window, div, prelude::*};
use merlin_protocol::{Answer, ExtensionInfo, Request};
use merlin_state::store::{AnchorName, PopoverName};
use merlin_state::surfaces::PopoverLayer;
use merlin_theme::Role;
use merlin_theme::chrome::panel_theme;
use merlin_theme::motion::{duration, presence};
use merlin_theme::tokens::{geometry, opacity};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::controls::Toggle;
use merlin_ui::feedback::{NoticeTone, notice};
use merlin_ui::leaving::use_held;
use merlin_ui::popover::{Frame, Placement, Popover, PopoverLook, auto_placement};
use merlin_ui::rows::{MenuTextButton, PopoverRow, menu_section, menu_separator, popover_body};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};
use merlin_ui::tooltip::TooltipSpec;
use merlin_ui::waiting::{TilesSize, tiles, tiles_while};

use crate::model::WindowModel;

/// The list as last asked for, and how asking went.
#[derive(Debug, Default)]
pub(crate) struct Listing {
    /// The popover was open last frame: opening it asks again.
    open: bool,
    loading: bool,
    pub(crate) data: Option<Vec<ExtensionInfo>>,
    pub(crate) error: Option<String>,
    /// A switch or Manage is on its way.
    pub(crate) busy: bool,
    pub(crate) action_error: Option<String>,
}

/// Asks for the list of extensions again.
pub(crate) fn load(listing: &Entity<Listing>, model: &Entity<WindowModel>, cx: &mut App) {
    listing.update(cx, |l, cx| {
        l.loading = true;
        l.error = None;
        cx.notify();
    });
    let answer = model.read(cx).engine().clone().request(&Request::ExtensionsList {}, cx);
    let listing = listing.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        listing.update(cx, |l, cx| {
            l.loading = false;
            match answer {
                Ok(Answer::Extensions(list)) => l.data = Some(list),
                Ok(other) => l.error = Some(format!("extensions.list answered {other:?}")),
                Err(error) => l.error = Some(error.0),
            }
            cx.notify();
        });
    })
    .detach();
}

/// Sends `request` for the popover; `then` runs on success.
pub(crate) fn act(
    listing: &Entity<Listing>,
    model: &Entity<WindowModel>,
    request: Request,
    then: impl FnOnce(&mut App) + 'static,
    cx: &mut App,
) {
    if listing.read(cx).busy {
        return;
    }
    listing.update(cx, |l, cx| {
        l.busy = true;
        l.action_error = None;
        cx.notify();
    });
    let answer = model.read(cx).engine().clone().request(&request, cx);
    let listing = listing.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        let ok = answer.is_ok();
        listing.update(cx, |l, cx| {
            l.busy = false;
            if let Err(error) = answer {
                l.action_error = Some(error.0);
            }
            cx.notify();
        });
        if ok {
            cx.update(then);
        }
    })
    .detach();
}

/// Where the popovers open: from the extension's own button if it is
/// pinned, else from the extensions button. Downwards from the toolbar or
/// upwards from the sidebar's bottom row.
fn anchor_and_bounds(model: &WindowModel, extension: Option<&str>) -> (Option<Frame>, (f32, f32), Placement) {
    let state = model.state();
    let own = extension.and_then(|id| model.pins.frame(id));
    let anchor = own.or_else(|| {
        state.anchors.get(&AnchorName::Extensions).map(|r| Frame {
            x: r.x as f32,
            y: r.y as f32,
            width: r.width as f32,
            height: r.height as f32,
        })
    });
    let bounds = (state.window_size.0 as f32, state.window_size.1 as f32);
    (anchor, bounds, auto_placement(anchor, bounds.1, anchor.is_some_and(|a| a.x >= bounds.0 / 2.0)))
}

/// Extensions for this page: run one, or switch it off. Only while `shown`:
/// with the address in the toolbar its page controls list them.
pub fn extensions_popover(model: &Entity<WindowModel>, shown: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = panel_theme(&theme(cx));
    let open = shown && model.read(cx).shown_popover() == Some(PopoverLayer::Shell(PopoverName::Extensions));
    let (anchor, bounds, placement) = anchor_and_bounds(model.read(cx), None);
    let listing = window.use_keyed_state("extensions-listing", cx, |_, _| Listing::default());
    let opened = open && !listing.read(cx).open;
    listing.update(cx, |l, _| l.open = open);
    if opened {
        load(&listing, model, cx);
    }
    let held = use_held(
        "extensions-held",
        (open && anchor.is_some()).then_some(anchor),
        presence::POPOVER.exit,
        theme.reduce_motion,
        window,
        cx,
    );
    let Some(held) = held else {
        return Popover::new("extensions-popover", "Extensions", false, None, bounds, |_, _, _| {}).into_any_element();
    };
    let anchor = held.value;
    let close = model.clone();
    let mut popover = Popover::new("extensions-popover", "Extensions", open, anchor, bounds, move |_, _, cx| {
        close.update(cx, |model, cx| model.close_popover(cx));
    })
    .toggled_by_anchor()
    .placement(placement)
    .leaving(held.leaving)
    .width(geometry::POPOVER);
    let (loading, data, error, busy) = {
        let l = listing.read(cx);
        (l.loading, l.data.clone(), l.error.clone().or_else(|| l.action_error.clone()), l.busy)
    };
    let rows: Vec<AnyElement> = data
        .iter()
        .flatten()
        .map(|ext| {
            let has_action = ext.has_action.unwrap_or(false);
            let detail = if !ext.enabled {
                "Off".to_owned()
            } else if has_action {
                ext.action_title
                    .clone()
                    .filter(|t| !t.is_empty() && *t != ext.name)
                    .unwrap_or_else(|| "Run on this page".to_owned())
            } else {
                "Runs on its own".to_owned()
            };
            let (switch_listing, switch_model, id) = (listing.clone(), model.clone(), ext.id.clone());
            let toggle = Toggle::new(
                gpui::ElementId::Name(format!("extension-toggle-{}", ext.id).into()),
                format!("{} enabled", ext.name),
                ext.enabled,
            )
            .disabled(!ext.can_toggle || busy)
            .on_change(move |enabled, _, cx| {
                let reload = (switch_listing.clone(), switch_model.clone());
                act(
                    &switch_listing,
                    &switch_model,
                    Request::ExtensionsSetEnabled { id: id.clone(), enabled },
                    move |cx| load(&reload.0, &reload.1, cx),
                    cx,
                );
            });
            // Only one with a button can be kept in the toolbar.
            let pin = (ext.enabled && has_action).then(|| {
                let (kept, pin_model, reload, id) = (ext.pinned, model.clone(), (listing.clone(), model.clone()), ext.id.clone());
                IconButton::new(
                    gpui::ElementId::Name(format!("extension-pin-{}", ext.id).into()),
                    format!("{} {}", if kept { "Unpin" } else { "Pin" }, ext.name),
                    if kept { "pin.fill" } else { "pin" },
                )
                .size(IconButtonSize::Compact)
                .tone(if kept { Role::TextAccent } else { Role::IconSecondary })
                .tip(Some(TooltipSpec::new(if kept { "Unpin" } else { "Pin" })))
                .on_click(move |_, _, cx| {
                    let reload = reload.clone();
                    let request = Request::ExtensionsPin { id: id.clone(), pinned: !kept };
                    act(&reload.0.clone(), &pin_model, request, move |cx| load(&reload.0, &reload.1, cx), cx);
                })
            });
            let icon = crate::pinned::extension_icon(model, &ext.id, &ext.icon, cx);
            let mut row = PopoverRow::new(gpui::ElementId::Name(format!("extension-{}", ext.id).into()), ext.name.clone())
                .detail(detail)
                .leading(div().when(!ext.enabled, |icon| icon.opacity(opacity::DISABLED)).child(icon))
                .tones(if ext.enabled { Role::TextPrimary } else { Role::TextSecondary }, Role::TextSecondary)
                .trailing(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_t(Space::Sm)
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(pin)
                        .child(toggle),
                );
            if ext.enabled && has_action && !busy {
                let (run_model, id) = (model.clone(), ext.id.clone());
                row = row.on_click(move |_, _, cx| run_model.update(cx, |model, cx| model.run_extension(id.clone(), cx)));
            }
            row.into_any_element()
        })
        .collect();
    let empty = data.as_ref().is_some_and(Vec::is_empty);
    let manage = (listing.clone(), model.clone());
    popover = popover
        .child(menu_section(
            "Extensions",
            tiles_while("extensions-loading", loading, TilesSize::Small, window, cx).map(IntoElement::into_any_element),
            &theme,
        ))
        .children(error.map(|e| popover_body(Space::Sm).child(notice("extensions-error", NoticeTone::Error, e, window, cx))))
        .when(empty, |p| {
            p.child(popover_body(Space::Sm).child(text(
                "No extensions yet. Add them from the Chrome Web Store and they appear here.",
                TextVariant::Body,
                Some(Role::TextSecondary),
                &theme,
            )))
        })
        .child(div().id("extensions-list").max_h(pt(geometry::SHEET_HEIGHT / 2.0)).overflow_y_scroll().children(rows))
        .child(menu_separator(&theme))
        .child(
            MenuTextButton::new("extensions-manage", "Manage extensions", move |_, _, cx| {
                let close = manage.1.clone();
                act(
                    &manage.0,
                    &manage.1,
                    Request::ExtensionsManage { id: None },
                    move |cx| close.update(cx, |model, cx| model.close_popover(cx)),
                    cx,
                );
            })
            .footer(),
        );
    popover.into_any_element()
}

/// An extension's own popup page, in place under its toolbar button.
/// Chromium sizes the page to its content; the popover follows. It stays
/// covered until its first load so it does not visibly resize.
pub fn extension_popup(model: &Entity<WindowModel>, page: Option<NativeView>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let popup = model.read(cx).snapshot().and_then(|s| s.extension_popup.clone());
    let open = popup.is_some() && model.read(cx).shown_popover() == Some(PopoverLayer::ExtensionPopup);
    let (anchor, bounds, placement) = anchor_and_bounds(model.read(cx), popup.as_ref().map(|p| p.extension_id.as_str()));
    let close = model.clone();
    let width = popup.as_ref().map_or(0.0, |p| p.width as f32) + geometry::HAIRLINE * 2.0;
    let label = popup.as_ref().map_or("Extension".to_owned(), |p| p.name.clone());
    let mut popover = Popover::new("extension-popup", label, open, anchor, bounds, move |_, _, cx| {
        close.update(cx, |model, cx| model.close_popover(cx));
    })
    .toggled_by_anchor()
    .placement(placement)
    .width(width)
    .look(PopoverLook::Flush);
    if let (true, Some(popup)) = (open, popup) {
        // Chromium can announce OnLoaded before its first auto-resize. Keep
        // dismissal active without flashing a tiny panel or attaching the
        // page at kMinSize. A genuinely minimum-sized popup still opens.
        if popup.width == 25.0 && popup.height == 25.0 {
            let since = window.use_keyed_state("extension-popup-measuring", cx, |_, _| Instant::now());
            if since.read(cx).elapsed() < duration::FAST {
                window.request_animation_frame();
                return div().absolute().inset_0().opacity(0.).child(popover).into_any_element();
            }
        }
        let radius = pt(Radius::Card.value() - geometry::HAIRLINE);
        popover = popover.child(
            div()
                .id("extension-popup-page")
                .aria_label(popup.name.clone())
                .relative()
                .w_full()
                .h(pt(popup.height as f32))
                .rounded(radius)
                .overflow_hidden()
                .fill(Role::ContentBackground, &theme)
                .children(page.map(|page| div().absolute().inset_0().child(page)))
                // The cover goes as soon as the page is ready: the page is a
                // window of its own and can't be seen through it.
                .when(!popup.ready, |slot| {
                    slot.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(radius)
                            .fill(Role::ContentBackground, &theme)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(tiles("extension-popup-loading", TilesSize::Large)),
                    )
                }),
        );
    }
    popover.into_any_element()
}

impl WindowModel {
    /// Runs an extension's action on this page; the popover closes once it does.
    pub fn run_extension(&mut self, id: String, cx: &mut gpui::Context<Self>) {
        let answer = self.engine().clone().request(&Request::ExtensionsRun { id }, cx);
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |model, cx| match answer {
                Ok(_) => model.update_state(cx, |state| state.popover = None),
                Err(error) => model.fail(error.0, cx),
            });
        })
        .detach();
    }
}
