//! Space menus, the sidebar header and the chip at the end of the tab strip.
//! Both layouts use the same switch, creation and management actions.

use std::collections::HashSet;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, Global, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};
use merlin_protocol::Request;
use merlin_state::favourite_folders::forget_data_folders;
use merlin_state::space_menu::{SpaceAction, Swatch, delete_question, next_swatch, space_action, space_menu, switch_menu};
use merlin_state::spaces::{SPACE_ICONS, Space, data_left_unused, data_of};
use merlin_state::store::{GroupDialog, Panel};
use merlin_state::workspace_theme::WorkspaceTheme;
use merlin_theme::palette::{ACCENTS, accent_label, accent_swatch};
use merlin_theme::tokens::{geometry, opacity, space};
use merlin_theme::{Role, Theme};
use merlin_ui::artwork::{picture, picture_element};
use merlin_ui::button::IconButton;
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::press::Interaction;
use merlin_ui::sidebar::shortcut_count;
use merlin_ui::style::{Radius, TextVariant, Tokens, color, pt, spoken, text, text_width, theme};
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

/// The colours a space can take from its menu: Merlin's accent swatches.
pub fn space_swatches(theme: &Theme) -> Vec<Swatch> {
    ACCENTS
        .iter()
        .map(|accent| Swatch {
            name: accent_label(*accent).to_owned(),
            theme: WorkspaceTheme::new(accent_swatch(theme.mode, *accent).0.to_hex()),
        })
        .collect()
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
    fn swatches(cx: &App) -> Vec<Swatch> {
        space_swatches(&theme(cx))
    }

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
        let swatches = Self::swatches(cx);
        let Some(items) = space_menu(&space_id, &prefs.spaces, &prefs.closed_spaces, active.as_deref(), &swatches) else {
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
                    let swatches = Self::swatches(cx);
                    let spaces = prefs::get(cx).spaces.clone();
                    if let Some(action) = space_action(&choice, &space_id, &spaces, &swatches) {
                        model.apply_space_action(action, cx);
                    }
                });
            },
            cx,
        );
    }

    fn apply_space_action(&mut self, action: SpaceAction, cx: &mut Context<Self>) {
        match action {
            SpaceAction::Go(id) => self.switch_space(id, cx),
            SpaceAction::New { own_data } => {
                let theme = next_swatch(&prefs::get(cx).spaces, &Self::swatches(cx));
                self.name_group(GroupDialog::NewSpace { theme, own_data }, cx);
            }
            SpaceAction::Reopen(id) => self.with_spaces(cx, |manager, facts| manager.reopen(facts, &id)),
            SpaceAction::Edit(id) => self.space_menu(id, cx),
            SpaceAction::Rename(space_id) => self.name_group(GroupDialog::RenameSpace { space_id }, cx),
            SpaceAction::Icon { space, icon } => {
                self.with_spaces(cx, |manager, facts| manager.update(facts, &space, |s| s.icon = icon));
            }
            SpaceAction::Theme { space, theme } => {
                self.with_spaces(cx, |manager, facts| manager.update(facts, &space, |s| s.theme = theme));
            }
            SpaceAction::EditTheme(id) => {
                self.switch_space(id, cx);
                self.open_panel(Panel::Settings, cx);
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

    /// Commands and saved Spaces in the sidebar footer.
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

/// The space showing, if the window has spaces.
fn active_space(model: &Entity<WindowModel>, cx: &App) -> Option<(Vec<Space>, Space)> {
    let active = model.read(cx).state().active_space.clone()?;
    let spaces = prefs::get(cx).spaces.clone();
    let space = spaces.iter().find(|s| s.id == active)?.clone();
    Some((spaces, space))
}

/// The sidebar's three illustrated symbols. Top tabs and native menus
/// still use the corresponding SF Symbols. Preserve other icons and emoji.
fn header_art(item: &Space, active: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let size = pt(if active { geometry::SPACE_ART } else { geometry::SPACE_ART - space::HAIR });
    let illustration: Option<(&str, &[u8])> = match item.icon.as_str() {
        "house" => Some(("space-lake", include_bytes!("../../../assets/spaces/lake.png"))),
        "leaf" => Some(("space-forest", include_bytes!("../../../assets/spaces/forest.png"))),
        "sun.max" => Some(("space-dunes", include_bytes!("../../../assets/spaces/dunes.png"))),
        _ => None,
    };
    if let Some((name, bytes)) = illustration
        && let Some(image) = picture(name, bytes, None, cx)
    {
        return picture_element(image).size(size).flex_none().into_any_element();
    }
    let theme = theme(cx);
    let prefs = prefs::get(cx);
    let accent = item
        .theme
        .as_ref()
        .or(prefs.workspace_theme.as_ref())
        .and_then(|workspace| workspace.stops.first())
        .and_then(|stop| merlin_theme::Rgba::parse(stop))
        .unwrap_or_else(|| theme.colors.get(Role::Accent));
    div()
        .size(size)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .radius(Radius::Sm)
        .bg(color(accent.with_alpha(opacity::GROUP_WASH)))
        .child(space_icon(&item.icon, Role::IconPrimary, IconSize::Small, &theme, window, cx))
        .into_any_element()
}

fn header_button(model: &Entity<WindowModel>, item: &Space, active: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let id = ElementId::from(SharedString::from(format!("space-{}", item.id)));
    let interaction = Interaction::of(&id, window, cx);
    let focus = window.last_input_was_keyboard() && interaction.focus.is_focused(window);
    let label = if active { format!("Space {}", item.name) } else { format!("Switch to {}", item.name) };
    let button = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label))
        .flex_none()
        .relative()
        .flex()
        .items_center()
        .justify_center()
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
        .child(header_art(item, active, window, cx))
        .map(|button| {
            if active {
                button
                    .min_w_0()
                    .flex_shrink(1.0)
                    .px(pt(space::XS))
                    .gap(pt(space::XS))
                    .child(text(item.name.clone(), TextVariant::BodyStrong, Some(Role::TextPrimary), &theme).min_w_0().truncate())
                    .child(icon("chevron.down", Role::IconSecondary, IconSize::Chevron, IconWeight::Semibold, &theme, window, cx))
            } else {
                button.w(pt(geometry::CONTROL))
            }
        });
    let tip = if active {
        TooltipSpec::new(item.name.clone()).detail("Switch or create a Space. Right-click to edit.")
    } else {
        TooltipSpec::new(item.name.clone())
    };
    let button = with_tooltip(interaction.wire(button, true), (id, "tip"), Some(tip), window, cx);
    let (go, to) = (model.clone(), item.id.clone());
    let button = button.on_click(move |_, _, cx| {
        go.update(cx, |model, cx| {
            if active {
                model.space_switch_menu(cx);
            } else {
                model.switch_space(to.clone(), cx);
            }
        })
    });
    let (menu, of) = (model.clone(), item.id.clone());
    context_menu(button, move |_, cx| menu.update(cx, |model, cx| model.space_menu(of.clone(), cx))).into_any_element()
}

/// The same picker as the tab strip, with room for two one-click shortcuts.
/// A private window has no Spaces and leaves this part of the title bar free.
pub fn space_header(model: &Entity<WindowModel>, room: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let prefs = prefs::get(cx);
    let active = model.read(cx).state().active_space.as_deref()?;
    let current = prefs.spaces.iter().find(|item| item.id == active)?;
    let name = text_width(&SharedString::from(current.name.clone()), TextVariant::BodyStrong, window);
    let count = shortcut_count(room, name, prefs.spaces.len() - 1);
    let picker = header_button(model, current, true, window, cx);
    let others = prefs
        .spaces
        .iter()
        .filter(|item| item.id != current.id)
        .take(count)
        .map(|item| header_button(model, item, false, window, cx));
    Some(
        div()
            .flex()
            .flex_row()
            .items_center()
            .w(pt(room))
            .flex_none()
            .child(picker)
            .child(div().flex_1().min_w_0())
            .children(others)
            .into_any_element(),
    )
}

/// The sidebar menu for commands, Library, Settings and saved Spaces.
pub fn more_button(model: &Entity<WindowModel>) -> AnyElement {
    let model = model.clone();
    IconButton::new("footer-more", "More", "ellipsis")
        .tip(Some(TooltipSpec::new("Command menu, Library and Settings")))
        .on_click(move |_, _, cx| model.update(cx, |model, cx| model.more_menu(cx)))
        .into_any_element()
}

/// The chip's width for the space showing, so the strip can leave it room.
pub fn space_chip_width(model: &Entity<WindowModel>, window: &Window, cx: &App) -> f32 {
    let Some((_, current)) = active_space(model, cx) else { return 0.0 };
    let words = text_width(&SharedString::from(current.name.clone()), TextVariant::Label, window);
    let inner = geometry::ICON_SMALL + space::XS + space::HAIR + words;
    (inner + space::SM * 2.0).ceil().min(geometry::STRIP_TAB_ACTIVE)
}

/// With tabs on top, the space showing at the end of the strip, as Zen
/// shows it when its sidebar is collapsed: its icon and name; a click lists
/// the spaces, a right-click opens its menu.
pub fn space_chip(model: &Entity<WindowModel>, width: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let (_, current) = active_space(model, cx)?;
    let theme = theme(cx);
    let id = ElementId::from("space-chip");
    let interaction = Interaction::of(&id, window, cx);
    let hovered = interaction.hovered(cx);
    let name = spoken(
        text(current.name.clone(), TextVariant::Label, Some(Role::TextSecondary), &theme)
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap(),
        "space-chip-name",
        current.name.clone(),
    );
    let chip = div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(format!("Space {}", current.name)))
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(space::XS + space::HAIR))
        .h(pt(geometry::STRIP_TAB_HEIGHT))
        .px(pt(space::SM))
        .flex_none()
        .w(pt(width))
        .radius(Radius::Tab)
        .when(hovered, |chip| chip.fill(Role::TabHover, &theme))
        .child(space_icon(&current.icon, Role::IconSecondary, IconSize::Small, &theme, window, cx))
        .child(name);
    let chip = interaction.wire(chip, true);
    let tip = TooltipSpec::new("Spaces").detail("Swipe with two fingers to change space");
    let chip = with_tooltip(chip, (id, "tip"), Some(tip), window, cx);
    let list = model.clone();
    let chip = chip.on_click(move |_, _, cx| list.update(cx, |model, cx| model.space_switch_menu(cx)));
    let (menu, of) = (model.clone(), current.id);
    Some(context_menu(chip, move |_, cx| menu.update(cx, |model, cx| model.space_menu(of.clone(), cx))).into_any_element())
}
