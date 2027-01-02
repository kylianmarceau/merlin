//! Space menus, the sidebar header and the chip at the end of the tab strip.
//! Both layouts use the same switch, creation and management actions.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, Global, InteractiveElement, IntoElement, ParentElement, Pixels, Point,
    SharedString, StatefulInteractiveElement, Styled, Window, div, point, prelude::FluentBuilder,
};
use merlin_protocol::Request;
use merlin_state::favourite_folders::forget_data_folders;
use merlin_state::prefs::SimpleKey;
use merlin_state::space_colour::for_new_space;
use merlin_state::space_menu::{SpaceAction, delete_question, space_action, space_menu, switch_menu};
use merlin_state::spaces::{SPACE_ICONS, Space, data_left_unused, data_of};
use merlin_state::store::{GroupDialog, Panel};
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::motion::press_scale;
use merlin_theme::tokens::{geometry, space};
use merlin_theme::{Role, Theme};
use merlin_ui::button::{IconButton, frame_probe, warmed};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::popover::Frame;
use merlin_ui::press::Interaction;
use merlin_ui::style::{Radius, TextVariant, Tokens, color, pt, text, text_width, theme};
use merlin_ui::tooltip::{TooltipSpec, with_tooltip};

use crate::model::WindowModel;
use crate::prefs;
use crate::tab_menu::menu_item;

/// Chromium's answer when the person cancels deleting a space's data.
const DELETE_CANCELLED: &str = "Space deletion was cancelled";

/// The data being deleted, in any window: a second deletion of it waits.
#[derive(Default)]
pub(crate) struct DeletingData(pub(crate) HashSet<String>);

impl Global for DeletingData {}

/// The colour a Space made now takes.
pub fn new_space_theme(cx: &App) -> WorkspaceTheme {
    for_new_space(&prefs::get(cx).spaces, theme(cx).accent).theme()
}

/// A space's icon: its symbol, or the emoji it was given.
pub fn space_icon(name: &str, tone: Role, size: IconSize, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    if SPACE_ICONS.contains(&name) || name == "plus" {
        return icon(name.to_owned(), tone, size, IconWeight::Semibold, theme, window, cx).into_any_element();
    }
    let variant = if size == IconSize::Small { TextVariant::Caption } else { TextVariant::Body };
    div()
        .w(pt(size.points()))
        .flex_none()
        .flex()
        .justify_center()
        .child(text(name.to_owned(), variant, Some(tone), theme).whitespace_nowrap())
        .into_any_element()
}

impl WindowModel {
    /// Shows space `id`.
    pub fn switch_space(&mut self, id: String, cx: &mut Context<Self>) {
        self.with_spaces(cx, |manager, facts| manager.switch_to(facts, &id, None));
    }

    /// The spaces to choose from, and New Space: both tab layouts.
    pub fn space_switch_menu(&mut self, cx: &mut Context<Self>) {
        let prefs = prefs::get(cx);
        let active = self.state().active_space.clone();
        let items = switch_menu(&prefs.spaces, &prefs.closed_spaces, active.as_deref());
        self.space_choice(items.into_iter().map(menu_item).collect(), active.unwrap_or_default(), cx);
    }

    /// A space's own menu, from a header button or the top chip.
    pub fn space_menu(&mut self, space_id: String, cx: &mut Context<Self>) {
        let prefs = prefs::get(cx);
        let active = self.state().active_space.clone();
        let accent = theme(cx).accent;
        let Some(items) = space_menu(&space_id, &prefs.spaces, &prefs.closed_spaces, active.as_deref(), accent) else {
            return;
        };
        self.space_choice(items.into_iter().map(menu_item).collect(), space_id, cx);
    }

    fn space_choice(&mut self, items: Vec<MenuItem>, space_id: String, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        show_menu(
            items,
            move |choice, cx| {
                let Some(choice) = choice else { return };
                let _ = this.update(cx, |model, cx| {
                    let spaces = prefs::get(cx).spaces.clone();
                    if let Some(action) = space_action(&choice, &space_id, &spaces) {
                        model.apply_space_action(action, cx);
                    }
                });
            },
            cx,
        );
    }

    /// Colours the space showing, or the window's own without one.
    pub(crate) fn wear(&mut self, theme: WorkspaceTheme, cx: &mut Context<Self>) {
        let showing = self.state().active_space.clone();
        match showing.filter(|id| prefs::get(cx).spaces.iter().any(|space| space.id == *id)) {
            Some(id) => self.with_spaces(cx, |manager, facts| manager.update(facts, &id, |s| s.theme = Some(theme))),
            None => prefs::set(cx, SimpleKey::workspace_theme, |p| p.workspace_theme = Some(theme)),
        }
    }

    fn apply_space_action(&mut self, action: SpaceAction, cx: &mut Context<Self>) {
        match action {
            SpaceAction::Go(id) => self.switch_space(id, cx),
            SpaceAction::New { own_data } => {
                let theme = Some(new_space_theme(cx));
                self.name_group(GroupDialog::NewSpace { theme, own_data }, cx);
            }
            SpaceAction::Reopen(id) => self.with_spaces(cx, |manager, facts| manager.reopen(facts, &id)),
            SpaceAction::Edit(id) => self.space_menu(id, cx),
            SpaceAction::Rename(space_id) => self.name_group(GroupDialog::RenameSpace { space_id }, cx),
            SpaceAction::Icon { space, icon } => {
                self.with_spaces(cx, |manager, facts| manager.update(facts, &space, |s| s.icon = icon));
            }
            SpaceAction::Theme { space, theme } => {
                self.with_spaces(cx, |manager, facts| manager.update(facts, &space, |s| s.theme = Some(theme)));
            }
            SpaceAction::EditTheme(id) => {
                self.switch_space(id, cx);
                self.close_panel(cx);
                self.show_colours(cx);
            }
            SpaceAction::Save(name) => {
                self.command(format!("space save {name}"), cx);
            }
            SpaceAction::Move { space, to } => self.with_spaces(cx, |manager, facts| manager.move_space(facts, &space, to)),
            SpaceAction::Close(id) => self.with_spaces(cx, |manager, facts| manager.close(facts, &id)),
            SpaceAction::Delete(id) => self.ask_to_delete_space(id, cx),
        }
    }

    /// Delete Space asks first: it closes the space's tabs, and deletes its
    /// data when no other space uses it.
    fn ask_to_delete_space(&mut self, space_id: String, cx: &mut Context<Self>) {
        let prefs = prefs::get(cx);
        let Some(space) = prefs.spaces.iter().find(|s| s.id == space_id).cloned() else { return };
        let tabs = self.snapshot().map_or(0, |snapshot| {
            snapshot.tabs.iter().filter(|t| !t.pinned && t.space.as_deref() == Some(space_id.as_str())).count()
        });
        let catalog: Vec<Space> = prefs.spaces.iter().chain(&prefs.closed_spaces).cloned().collect();
        let items = delete_question(&space, tabs, &catalog).into_iter().map(menu_item).collect();
        let confirmed = data_left_unused(&catalog, &space_id).then(|| data_of(&space).to_owned());
        let this = cx.weak_entity();
        show_menu(
            items,
            move |choice, cx| {
                if choice.as_deref() != Some("yes") {
                    return;
                }
                let _ = this.update(cx, |model, cx| {
                    model.with_spaces(cx, |manager, facts| manager.delete(facts, &space_id, confirmed.as_deref()));
                });
            },
            cx,
        );
    }

    /// Deletes space `space` with its data, which no other space uses: the
    /// space is marked first, so a deletion cut short is finished from its
    /// menu, then Chromium deletes the data, then the space is forgotten.
    pub(crate) fn delete_space_data(&mut self, space: String, data: String, cx: &mut Context<Self>) {
        let prefs = prefs::get(cx);
        let catalog: Vec<Space> = prefs.spaces.iter().chain(&prefs.closed_spaces).cloned().collect();
        // A menu in another window can be open while this one finishes switching.
        let deleting = cx.default_global::<DeletingData>();
        if !data_left_unused(&catalog, &space) || !prefs.spaces.iter().any(|s| s.id == space) || deleting.0.contains(&data) {
            return;
        }
        deleting.0.insert(data.clone());
        let marked = prefs.spaces.iter().map(|s| if s.id == space { Space { deleting: true, ..s.clone() } } else { s.clone() });
        prefs::set_spaces(cx, marked.collect(), None);
        let answer = self.engine().request_within(
            &Request::SpacesDeleteData { data: data.clone() },
            merlin_protocol::client::DELETE_DATA_TIMEOUT,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let result = answer.await;
            let _ = this.update(cx, |model, cx| {
                cx.default_global::<DeletingData>().0.remove(&data);
                let spaces = prefs::get(cx).spaces.clone();
                match result {
                    Ok(_) => {
                        // WebKit's copy goes too; its failure is only a notice.
                        let model = cx.entity().downgrade();
                        crate::webkit::remove_data(&data, move |error| {
                            let Some(error) = error else { return };
                            crate::gpui_app::later(move |cx| {
                                let _ = model.update(cx, |model, cx| model.show_message(&error, true, cx));
                            });
                        });
                        let folders = forget_data_folders(&prefs::get(cx).favourite_folders, &data);
                        prefs::set_favourite_folders(cx, folders, None);
                        prefs::set_spaces(cx, spaces.into_iter().filter(|s| s.id != space).collect(), None);
                    }
                    Err(error) => {
                        if error.0 == DELETE_CANCELLED {
                            let unmarked = spaces
                                .iter()
                                .map(|s| if s.id == space { Space { deleting: false, ..s.clone() } } else { s.clone() });
                            prefs::set_spaces(cx, unmarked.collect(), None);
                        }
                        model.fail(error.0, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// Commands and saved Spaces, from the sidebar's More button.
    pub fn more_menu(&mut self, cx: &mut Context<Self>) {
        let action = |id: &str, title: &str, symbol: &str| MenuItem::Action {
            id: id.to_owned().into(),
            title: title.to_owned().into(),
            enabled: true,
            checked: false,
            destructive: false,
            symbol: Some(symbol.to_owned().into()),
        };
        let mut items = vec![
            action("command", "Command Menu", "command"),
            action("library", "Library", "books.vertical"),
            action("settings", "Settings…", "gearshape"),
        ];
        // A release waiting: it opens Settings' updates.
        if let Some(release) = crate::updates::state(cx).update {
            items.push(MenuItem::Action {
                id: "updates".into(),
                title: format!("{} Available…", release.name).into(),
                enabled: true,
                checked: false,
                destructive: false,
                symbol: None,
            });
        }
        items.extend([MenuItem::Separator, action("saved", "Saved Spaces…", "square.stack")]);
        let this = cx.weak_entity();
        show_menu(
            items,
            move |choice, cx| {
                let _ = this.update(cx, |model, cx| match choice.as_deref() {
                    Some("command") => {
                        model.command("palette menu", cx);
                    }
                    Some("library") => model.open_panel(Panel::History, cx),
                    Some("settings") => model.open_panel(Panel::Settings, cx),
                    Some("updates") => model.open_panel(Panel::Updates, cx),
                    Some("saved") => {
                        model.command("space", cx);
                    }
                    _ => {}
                });
            },
            cx,
        );
    }
}

/// Where something is in the window.
pub(crate) type Spot = Rc<Cell<Option<Point<Pixels>>>>;

/// Notes where its parent has the space's icon, or would have it: at its
/// start. Another space's colours run out from there.
pub(crate) fn space_spot(model: &Entity<WindowModel>, cx: &App) -> impl IntoElement + use<> {
    let spot = model.read(cx).space_spot.clone();
    frame_probe(Rc::new(move |frame: Frame, _, _| {
        let (from_start, down) = (frame.width.min(frame.height) / 2.0, frame.height / 2.0);
        spot.set(Some(point(pt(frame.x + from_start), pt(frame.y + down))));
    }))
}

/// The space showing, if the window has spaces.
pub(crate) fn active_space(model: &Entity<WindowModel>, cx: &App) -> Option<Space> {
    let active = model.read(cx).state().active_space.as_deref()?;
    prefs::get(cx).spaces.iter().find(|space| space.id == active).cloned()
}

/// Whether the window has a space to show; a private one has none.
pub fn shows_space(model: &Entity<WindowModel>, cx: &App) -> bool {
    active_space(model, cx).is_some()
}

/// Only the title and chevron open the picker. Leave the rest of the
/// header free to drag the window, including the whole row in private windows.
pub fn space_header(model: &Entity<WindowModel>, room: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let current = active_space(model, cx)?;
    let theme = theme(cx);
    let id = ElementId::from("space-title");
    let interaction = Interaction::of(&id, window, cx);
    let focus = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let gap = space::XS + space::HAIR;
    // In a tight header the chevron goes before any of the name does.
    let words = text_width(&current.name.clone().into(), TextVariant::BodyStrong, window).ceil();
    let chevron = words + gap + IconSize::Chevron.points() + 2.0 * geometry::SIDEBAR_INSET <= room;
    let button = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(format!("Space {}", current.name)))
        .min_w_0()
        .max_w(pt(room))
        .px(pt(geometry::SIDEBAR_INSET))
        .gap(pt(gap))
        .relative()
        .flex()
        .items_center()
        .h(pt(geometry::BUTTON))
        .radius(Radius::Control)
        .when(interaction.hovered(cx), |button| button.fill(Role::TabHover, &theme))
        .when(interaction.pressed(cx), |button| button.fill(Role::TabPressed, &theme))
        .when(focus, |button| {
            button.child(
                div()
                    .absolute()
                    .inset_0()
                    .radius(Radius::Control)
                    .border(pt(geometry::FOCUS_RING))
                    .border_color(color(theme.colors.get(Role::FocusRing))),
            )
        })
        .child(space_spot(model, cx))
        .child(text(current.name.clone(), TextVariant::BodyStrong, Some(Role::TextPrimary), &theme).min_w_0().truncate())
        .when(chevron, |button| {
            button.child(icon("chevron.down", Role::IconSecondary, IconSize::Chevron, IconWeight::Semibold, &theme, window, cx))
        });
    let tip = TooltipSpec::new(current.name).detail("Switch or create a Space. Right-click to edit.");
    let button = with_tooltip(interaction.wire(button, true), (id, "tip"), Some(tip), window, cx);
    let go = model.clone();
    let button = button.on_click(move |_, _, cx| go.update(cx, |model, cx| model.space_switch_menu(cx)));
    let menu = model.clone();
    Some(
        context_menu(button, move |_, cx| menu.update(cx, |model, cx| model.space_menu(current.id.clone(), cx)))
            .into_any_element(),
    )
}

/// The sidebar menu for commands, Library, Settings and saved Spaces.
pub fn more_button(model: &Entity<WindowModel>) -> AnyElement {
    let model = model.clone();
    IconButton::new("sidebar-more", "More", "ellipsis")
        .tip(Some(TooltipSpec::new("Command menu, Library and Settings")))
        .on_click(move |_, _, cx| model.update(cx, |model, cx| model.more_menu(cx)))
        .into_any_element()
}

/// With tabs on top, the space showing, in the pill at the end of the strip:
/// its icon. A click lists the spaces, a right-click opens its menu.
pub fn pill_space(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let current = active_space(model, cx)?;
    let theme = theme(cx);
    let id = ElementId::from("space-chip");
    let interaction = Interaction::of(&id, window, cx);
    let pressed = interaction.pressed(cx);
    let over = interaction.hovered(cx) && !pressed;
    let warm = warmed(&id, Role::FillTransparent, Role::FillHover, over, &theme, window, cx);
    let scale = interaction.scale(press_scale::ICON, window, cx);
    let focused = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let button = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(format!("Space {}", current.name)))
        .flex_none()
        .w(pt(geometry::PILL_BUTTON))
        .h(pt(geometry::CONTROL_COMPACT))
        .radius(Radius::Pill)
        .flex()
        .items_center()
        .justify_center()
        .bg(if pressed { color(theme.colors.get(Role::FillPressed)) } else { warm })
        .border(pt(geometry::FOCUS_RING))
        .border_color(color(theme.colors.get(if focused { Role::FocusRing } else { Role::FillTransparent })))
        .child(space_spot(model, cx))
        .child(div().scale(scale).child(space_icon(&current.icon, Role::IconPrimary, IconSize::Medium, &theme, window, cx)));
    let button = interaction.wire(button, true);
    let tip = TooltipSpec::new(SharedString::from(current.name.clone())).detail("Swipe with two fingers to change space");
    let button = with_tooltip(button, (id, "tip"), Some(tip), window, cx);
    let list = model.clone();
    let button = button.on_click(move |_, _, cx| list.update(cx, |model, cx| model.space_switch_menu(cx)));
    let (menu, of) = (model.clone(), current.id);
    Some(context_menu(button, move |_, cx| menu.update(cx, |model, cx| model.space_menu(of.clone(), cx))).into_any_element())
}
