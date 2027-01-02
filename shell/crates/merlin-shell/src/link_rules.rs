//! Settings › General › "Where links from other apps open": the link rules,
//! in order, what happens to every other link, and a link to try them with.

use std::rc::Rc;

use gpui::{AnyElement, App, Context, ElementId, FontWeight, SharedString, Window, div, prelude::*};
use merlin_macos::apps::{AppName, choose_app, link_apps};
use merlin_state::link_rules::{Link, LinkPlace, LinkRule, LinkSource, MAX_RULES, first_match, is_site, next_key};
use merlin_state::prefs::{ShellPrefs, SimpleKey};
use merlin_state::settings::Section;
use merlin_state::store::Panel;
use merlin_theme::Role;
use merlin_theme::motion::controls::choices::FOLDED;
use merlin_theme::tokens::{font, geometry, space};
use merlin_ui::button::{Button, ButtonSize, IconButton, IconButtonSize};
use merlin_ui::controls::{PopUp, Toggle};
use merlin_ui::field::{Field, FieldEvent};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::menu::{MenuItem, context_menu, show_menu};
use merlin_ui::motion::use_eased;
use merlin_ui::overlay::FormRow;
use merlin_ui::reorder::{Along, moved, use_reorder};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, pt, text, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;
use crate::settings::{Data, Pane, row_id};
use crate::settings_fields::{FieldLook, row_field};

/// The group's heading, which "Edit Rule" shows.
pub const HEADING: &str = "Where links from other apps open";

/// Each rule's height, so they can be put in order.
const ROW: f32 = geometry::ROW_TALL - space::XS;
const SITE_FIELD: f32 = 140.0;
/// The menu item that asks for an app.
const OTHER: &str = "another";

/// Opens Settings at the rules.
pub fn show_rules(model: &mut WindowModel, cx: &mut Context<WindowModel>) {
    model.settings_at = Some((Section::General, HEADING));
    model.update_state(cx, |state| {
        state.panel = Some(Panel::Settings);
        state.popover = None;
    });
}

/// What the group keeps while Settings is open.
#[derive(Default)]
pub struct LinkRulesData {
    /// The Mac's apps, read when a menu first needs them.
    apps: Option<Vec<AppName>>,
    /// A site rule just added: the keyboard goes to it.
    focus: Option<u64>,
    try_url: String,
    try_app: Option<String>,
}

fn change(cx: &mut App, edit: impl FnOnce(&mut Vec<LinkRule>)) {
    let mut rules = crate::prefs::get(cx).link_rules.clone();
    edit(&mut rules);
    crate::prefs::set_link_rules(cx, rules);
}

fn change_rule(cx: &mut App, key: u64, edit: impl FnOnce(&mut LinkRule)) {
    change(cx, |rules| {
        if let Some(rule) = rules.iter_mut().find(|rule| rule.key == key) {
            edit(rule);
        }
    });
}

/// The places a link can open, for a pop-up.
fn places(prefs: &ShellPrefs) -> Vec<(SharedString, SharedString)> {
    [LinkPlace::Tab, LinkPlace::Compact]
        .into_iter()
        .chain(prefs.spaces.iter().filter(|space| !space.deleting).map(|space| LinkPlace::Space(space.id.clone())))
        .map(|place| (place.encode().into(), place.name(&prefs.spaces).into()))
        .collect()
}

fn place_menu(
    id: impl Into<ElementId>,
    label: &'static str,
    place: &LinkPlace,
    prefs: &ShellPrefs,
    on: impl Fn(LinkPlace, &mut App) + 'static,
) -> PopUp {
    PopUp::new(id, label, place.now(&prefs.spaces).encode(), places(prefs)).on_change(move |value, _, cx| {
        if let Some(place) = LinkPlace::parse(&value) {
            on(place, cx);
        }
    })
}

/// The Mac's apps with the ones the rules name.
fn apps(data: &Data, prefs: &ShellPrefs, cx: &mut App) -> Vec<AppName> {
    if data.read(cx).links.apps.is_none() {
        let found = link_apps();
        data.update(cx, |d, _| d.links.apps = Some(found));
    }
    let mut apps = data.read(cx).links.apps.clone().unwrap_or_default();
    for rule in &prefs.link_rules {
        if let LinkSource::App { id, name } = &rule.from
            && !apps.iter().any(|app| app.id.eq_ignore_ascii_case(id))
        {
            apps.push(AppName { id: id.clone(), name: name.clone() });
        }
    }
    apps
}

/// A pop-up of apps; `on` is given the one chosen.
fn app_menu(
    id: impl Into<ElementId>,
    label: &'static str,
    app: &AppName,
    apps: &[AppName],
    on: impl Fn(AppName, &mut App) + 'static,
) -> PopUp {
    let (known, on) = (apps.to_vec(), Rc::new(on));
    let mut options: Vec<(SharedString, SharedString)> =
        apps.iter().map(|app| (app.id.clone().into(), app.name.clone().into())).collect();
    if !apps.iter().any(|known| known.id == app.id) {
        options.insert(0, (app.id.clone().into(), app.name.clone().into()));
    }
    options.push((OTHER.into(), "Another App…".into()));
    PopUp::new(id, label, app.id.clone(), options).on_change(move |value, _, cx| {
        if value != OTHER {
            if let Some(app) = known.iter().find(|app| app.id == value.as_ref()).cloned() {
                on(app, cx);
            }
            return;
        }
        // The Mac's own panel holds everything up while it is open, so the
        // list folds first.
        let on = on.clone();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(FOLDED).await;
            crate::gpui_app::later(move |cx| {
                if let Some(app) = choose_app() {
                    on(app, cx);
                }
            });
        })
        .detach();
    })
}

/// "Links from", "open in".
fn words(said: &'static str, theme: &merlin_theme::Theme) -> impl IntoElement {
    text(said, TextVariant::Body, None, theme).font_weight(FontWeight(font::weight::REGULAR)).flex_none().whitespace_nowrap()
}

/// The two groups: the rules, and trying them.
pub fn groups(pane: &Pane, prefs: &ShellPrefs, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let theme = theme(cx).settings();
    let data = pane.data.clone();
    let apps = apps(&data, prefs, cx);
    let (focus, try_url, try_app) = {
        let links = &data.read(cx).links;
        (links.focus, links.try_url.clone(), links.try_app.clone())
    };
    if focus.is_some() {
        data.update(cx, |d, _| d.links.focus = None);
    }
    let rules = &prefs.link_rules;
    let trying = is_site(&try_url);
    let hit = trying.then(|| first_match(rules, Link { url: &whole(&try_url), app: try_app.as_deref() }));

    let order = use_reorder(
        "link-rules",
        rules.len(),
        ROW + geometry::HAIRLINE,
        Along::Down,
        theme.reduce_motion,
        |from, to, cx| change(cx, |rules| *rules = moved(rules, from, to)),
        window,
        cx,
    );
    let mut rows: Vec<AnyElement> = Vec::with_capacity(rules.len() + 1);
    for (index, rule) in rules.iter().enumerate() {
        let key = rule.key;
        let id = |part: &str| ElementId::Name(format!("link-rule-{part}-{key}").into());
        let from: Vec<AnyElement> = match &rule.from {
            LinkSource::App { id: app, name } => {
                let app = AppName { id: app.clone(), name: name.clone() };
                let menu = app_menu(id("app"), "App", &app, &apps, move |app, cx| {
                    change_rule(cx, key, |rule| rule.from = LinkSource::App { id: app.id, name: app.name });
                });
                vec![
                    words("Links from", &theme).into_any_element(),
                    div().min_w_0().flex_shrink_1().child(menu).into_any_element(),
                ]
            }
            LinkSource::Site(site) => {
                let look = FieldLook { text: site, placeholder: "site.example", label: "Site".into(), focus: focus == Some(key) };
                let field = row_field(
                    id("site"),
                    look,
                    move |event, text, cx| {
                        if *event == FieldEvent::Changed {
                            change_rule(cx, key, |rule| rule.from = LinkSource::Site(text.trim().to_owned()));
                        }
                    },
                    window,
                    cx,
                );
                vec![
                    words("Links to", &theme).into_any_element(),
                    div().w(pt(SITE_FIELD)).flex_none().child(Field::new(field)).into_any_element(),
                ]
            }
        };
        let to =
            place_menu(id("place"), "Open in", &rule.to, prefs, move |place, cx| change_rule(cx, key, |rule| rule.to = place));
        let remove = IconButton::new(id("remove"), "Remove This Rule", "xmark")
            .size(IconButtonSize::Small)
            .tip(Some(TooltipSpec::new("Remove This Rule")))
            .on_click(move |_, _, cx| change(cx, |rules| rules.retain(|rule| rule.key != key)));
        let (offset, lifted) = order.offset(index, window, cx);
        let grip = div()
            .id(id("grip"))
            .relative()
            .flex_none()
            .w(pt(geometry::ICON))
            .h(pt(geometry::CONTROL))
            .ml(pt(-space::XS))
            .flex()
            .items_center()
            .justify_center()
            .cursor_grab()
            .child(icon("line.3.horizontal", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx))
            .child(order.grip(index));
        let line = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::SM))
            .children(from)
            .child(words("open in", &theme))
            .child(div().min_w_0().flex_shrink_1().child(to));
        let fits = use_eased(id("fits"), hit == Some(Some(index)), theme.reduce_motion, window, cx) as f32;
        let row = div()
            .id(id("row"))
            .relative()
            .h(pt(ROW))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::SM))
            .top(pt(offset))
            .when(lifted, |row| row.radius(Radius::Control).fill(Role::SurfaceCard, &theme))
            .children((fits > 0.0).then(|| lit(fits, &theme)))
            .child(grip)
            .child(line)
            .child(remove);
        let last = rules.len() - 1;
        let row = context_menu(row, move |_, cx| {
            let items = vec![
                MenuItem::action("up", "Move Up").enabled(index > 0),
                MenuItem::action("down", "Move Down").enabled(index < last),
                MenuItem::Separator,
                MenuItem::action("remove", "Remove"),
            ];
            show_menu(
                items,
                move |chosen, cx| match chosen.as_deref() {
                    Some("up") => change(cx, |rules| *rules = moved(rules, index, index - 1)),
                    Some("down") => change(cx, |rules| *rules = moved(rules, index, index + 1)),
                    Some("remove") => change(cx, |rules| rules.retain(|rule| rule.key != key)),
                    _ => {}
                },
                cx,
            );
        });
        rows.push(if lifted {
            // Over the ones it passes.
            merlin_ui::surface::layer(merlin_ui::surface::Level::Popover, row).into_any_element()
        } else {
            row.into_any_element()
        });
    }

    // What happens to every other link, and the button that adds a rule.
    let rest = place_menu("link-rest", "Everything else opens in", &prefs.external_links, prefs, |place, cx| {
        crate::prefs::set(cx, SimpleKey::external_links, |prefs| prefs.external_links = place);
    });
    let (add_data, add_apps, spaces) = (data.clone(), apps.clone(), prefs.spaces.clone());
    let add = Button::new("link-add", "Add Rule").size(ButtonSize::Small).disabled(rules.len() >= MAX_RULES).on_click(
        move |_, _, cx| {
            let (data, apps, spaces) = (add_data.clone(), add_apps.clone(), spaces.clone());
            let items = vec![
                MenuItem::action("app", "Links From an App").symbol("app"),
                MenuItem::action("site", "Links to a Site").symbol("globe"),
            ];
            show_menu(
                items,
                move |chosen, cx| {
                    // Somewhere other than where links go already.
                    let to = spaces
                        .iter()
                        .find(|space| !space.deleting)
                        .map_or(LinkPlace::Compact, |s| LinkPlace::Space(s.id.clone()));
                    let from = match chosen.as_deref() {
                        Some("app") => {
                            let taken = crate::prefs::get(cx).link_rules.clone();
                            let used = |id: &str| {
                                taken.iter().any(|r| matches!(&r.from, LinkSource::App { id: other, .. } if other == id))
                            };
                            let Some(app) = apps.iter().find(|app| !used(&app.id)).or(apps.first()) else { return };
                            LinkSource::App { id: app.id.clone(), name: app.name.clone() }
                        }
                        Some("site") => LinkSource::Site(String::new()),
                        _ => return,
                    };
                    let mut added = 0;
                    let typed = matches!(from, LinkSource::Site(_));
                    change(cx, |rules| {
                        added = next_key(rules);
                        rules.push(LinkRule { key: added, from, to });
                    });
                    data.update(cx, |d, cx| {
                        d.links.focus = typed.then_some(added);
                        cx.notify();
                    });
                },
                cx,
            );
        },
    );
    let fits = use_eased("link-rest-fits", hit == Some(None), theme.reduce_motion, window, cx) as f32;
    rows.push(
        div()
            .relative()
            .min_h(pt(ROW))
            .flex()
            .flex_row()
            .items_center()
            .gap(pt(space::SM))
            .children((fits > 0.0).then(|| lit(fits, &theme)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(pt(space::SM))
                    .child(words(if rules.is_empty() { "They open in" } else { "Everything else opens in" }, &theme))
                    .child(div().min_w_0().flex_shrink_1().child(rest)),
            )
            .child(add)
            .into_any_element(),
    );
    let note = if rules.is_empty() {
        "Send links from one app, or to one site, to a space of their own."
    } else {
        "The first rule that fits is used."
    };
    let mut parts = vec![pane.group("link-rules", Some(HEADING), Some(note.into()), rows, window, cx)];
    if !rules.is_empty() {
        parts.push(tester(pane, prefs, &apps, (try_url, try_app), hit, window, cx));
    }
    parts
}

/// A typed address as a link.
fn whole(typed: &str) -> String {
    let typed = typed.trim();
    if typed.contains("://") { typed.to_owned() } else { format!("https://{typed}") }
}

/// The wash behind the rule the tried link fits.
fn lit(amount: f32, theme: &merlin_theme::Theme) -> impl IntoElement {
    div()
        .absolute()
        .top(pt(space::XS))
        .bottom(pt(space::XS))
        .left(pt(space::XS - space::MD))
        .right(pt(space::XS - space::MD))
        .radius(Radius::Control)
        .fill(Role::AccentSoft, theme)
        .opacity(amount)
}

/// "Try a link", and whether the rules count inside Merlin.
fn tester(
    pane: &Pane,
    prefs: &ShellPrefs,
    apps: &[AppName],
    (url, app): (String, Option<String>),
    hit: Option<Option<usize>>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = theme(cx).settings();
    let typing = pane.data.clone();
    let look = FieldLook { text: &url, placeholder: "Paste a link", label: "Link to try".into(), focus: false };
    let field = row_field(
        "link-try",
        look,
        move |event, text, cx| {
            if *event == FieldEvent::Changed {
                typing.update(cx, |d, cx| {
                    text.clone_into(&mut d.links.try_url);
                    cx.notify();
                });
            }
        },
        window,
        cx,
    );
    let from = apps
        .iter()
        .find(|known| app.as_deref() == Some(known.id.as_str()))
        .cloned()
        .unwrap_or_else(|| AppName { id: String::new(), name: "Any app".into() });
    let choosing = pane.data.clone();
    let menu = app_menu("link-try-app", "From", &from, apps, move |app, cx| {
        choosing.update(cx, |d, cx| {
            // One only just named joins the list.
            if let Some(apps) = &mut d.links.apps
                && !apps.iter().any(|known| known.id == app.id)
            {
                apps.push(app.clone());
            }
            d.links.try_app = Some(app.id);
            cx.notify();
        });
    });
    let answer = hit.map(|index| {
        let place = index.map_or(&prefs.external_links, |index| &prefs.link_rules[index].to);
        format!("Opens in {}", place.spoken(&prefs.spaces))
    });
    let row = div()
        .min_h(pt(ROW))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(pt(space::SM))
        .pad_y(Space::Sm)
        .child(div().flex_1().flex_basis(pt(SITE_FIELD)).min_w_0().child(Field::new(field)))
        .child(words("from", &theme))
        .child(div().min_w_0().flex_shrink_1().child(menu))
        .children(answer.map(|answer| {
            div().id("link-answer").role(gpui::Role::Status).aria_label(SharedString::from(answer.clone())).flex_none().child(
                text(answer, TextVariant::Body, Some(Role::TextAccent), &theme)
                    .font_weight(FontWeight(font::weight::SEMIBOLD))
                    .whitespace_nowrap(),
            )
        }))
        .into_any_element();
    let title = "Use these rules inside Merlin too";
    let inside = FormRow::new(row_id(title), title)
        .lit(pane.lit(title))
        .detail("For links you click on pages.")
        .control(Toggle::new("settings-toggle-link-inside", title, prefs.link_rules_inside).capsule(true).on_change(
            |on, _, cx| {
                crate::prefs::set(cx, SimpleKey::link_rules_inside, |prefs| prefs.link_rules_inside = on);
            },
        ))
        .into_any_element();
    pane.group("link-try", Some("Try a link"), None, vec![row, inside], window, cx)
}
