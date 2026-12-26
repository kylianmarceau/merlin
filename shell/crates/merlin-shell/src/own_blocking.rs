//! Settings › Blocking: what the person hid on sites, their own rules, and
//! the filter lists they added by address.

use gpui::{AnyElement, App, ElementId, Entity, FontWeight, SharedString, Window, div, prelude::*};
use merlin_protocol::types::OwnList;
use merlin_protocol::{Answer, Request};
use merlin_state::block_rules::{Meaning, RuleRows, about_list, verdict};
use merlin_theme::Role;
use merlin_theme::tokens::{font, space};
use merlin_ui::button::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use merlin_ui::feedback::spinner;
use merlin_ui::field::{Field, FieldEvent};
use merlin_ui::overlay::FormRow;
use merlin_ui::style::{Space, TextVariant, Tokens, pt, text, theme};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;
use crate::settings::{Data, Pane, ask, row_id};
use crate::settings_fields::{FieldLook, row_field};

/// What these groups keep while Settings is open.
#[derive(Default)]
pub struct BlockingData {
    pub rules: Option<RuleRows>,
    /// The rule the keyboard goes to.
    focus: Option<u64>,
    /// A list being added: its address, whether it is on its way, and why
    /// it didn't come.
    adding: Option<Adding>,
}

#[derive(Clone, Default)]
struct Adding {
    url: String,
    busy: bool,
    error: Option<String>,
    fresh: bool,
}

/// Sends the rules as they are now, if they changed.
pub fn save_rules(data: &Data, model: &Entity<WindowModel>, cx: &mut App) {
    if let Some(rules) = data.update(cx, |d, _| d.blocking.rules.as_mut().and_then(RuleRows::take_unsaved)) {
        ask(data, model, Request::AdblockSetRules { rules }, |_, _| {}, cx);
    }
}

/// Asks Chromium's blocker whether it can use the rule in row `key`.
fn check(data: &Data, model: &Entity<WindowModel>, key: u64, cx: &mut App) {
    let row = data.read(cx).blocking.rules.as_ref().and_then(|rules| rules.rows.iter().find(|row| row.key == key));
    let Some(rule) = row.map(|row| row.text.trim().to_owned()).filter(|rule| !rule.is_empty()) else { return };
    let answer = model.read(cx).engine().clone().request(&Request::AdblockCheckRule { rule: rule.clone() }, cx);
    let data = data.clone();
    cx.spawn(async move |cx| {
        if let Ok(Answer::RuleProblem(problem)) = answer.await {
            data.update(cx, |d, cx| {
                let rows = d.blocking.rules.iter_mut().flat_map(|rules| &mut rules.rows);
                for row in rows.filter(|row| row.key == key) {
                    row.checked = Some((rule.clone(), problem.clone()));
                }
                cx.notify();
            });
        }
    })
    .detach();
}

/// "Hidden by you" and "Your rules".
pub fn yours(pane: &Pane, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let Some(p) = &pane.prefs else { return Vec::new() };
    vec![hidden(pane, &p.adblock.hidden, window, cx), rules(pane, &p.adblock.rules, window, cx)]
}

fn quiet(words: &'static str, cx: &App) -> AnyElement {
    let theme = theme(cx).settings();
    div()
        .py(pt(space::MD))
        .child(text(words, TextVariant::Body, Some(Role::TextSecondary), &theme).font_weight(FontWeight(font::weight::REGULAR)))
        .into_any_element()
}

fn hidden(pane: &Pane, hidden: &[merlin_protocol::types::HiddenBlock], window: &mut Window, cx: &mut App) -> AnyElement {
    let mut rows: Vec<AnyElement> = hidden
        .iter()
        .map(|block| {
            let (data, model, put_back) = (pane.data.clone(), pane.model.clone(), block.clone());
            let id = format!("{} {}", block.site, block.selector);
            FormRow::new(row_id(&id), block.label.clone())
                .detail(block.site.clone())
                .control(
                    Button::new(ElementId::Name(format!("settings-put-back-{id}").into()), "Put Back")
                        .size(ButtonSize::Small)
                        .on_click(move |_, _, cx| {
                            let request =
                                Request::AdblockPutBack { site: put_back.site.clone(), selector: put_back.selector.clone() };
                            ask(&data, &model, request, |d, _| d.reload_prefs = true, cx);
                        }),
                )
                .into_any_element()
        })
        .collect();
    if rows.is_empty() {
        rows.push(quiet("Nothing yet. Press gz on a page to hide something.", cx));
    }
    pane.group("hidden", Some("Hidden by you"), None, rows, window, cx)
}

fn rules(pane: &Pane, saved: &[String], window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let (data, model) = (pane.data.clone(), pane.model.clone());
    if data.read(cx).blocking.rules.is_none() {
        let rows = RuleRows::new(saved);
        let keys: Vec<u64> = rows.rows.iter().map(|row| row.key).collect();
        data.update(cx, |d, _| d.blocking.rules = Some(rows));
        for key in keys {
            check(&data, &model, key, cx);
        }
    }
    let focus = data.read(cx).blocking.focus;
    if focus.is_some() {
        data.update(cx, |d, _| d.blocking.focus = None);
    }
    let rows = data.read(cx).blocking.rules.as_ref().map(|rules| rules.rows.clone()).unwrap_or_default();
    let count = rows.len();
    let rows: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let key = row.key;
            let id = |part: &str| ElementId::Name(format!("block-rule-{part}-{key}").into());
            let (typed, asked) = (data.clone(), model.clone());
            let look = FieldLook {
                text: &row.text,
                placeholder: "Add a rule, like ||ads.example^",
                label: SharedString::from(format!("Rule {}", index + 1)),
                focus: focus == Some(key),
            };
            let field = row_field(
                id("field"),
                look,
                move |event, text, cx| match event {
                    FieldEvent::Changed => {
                        typed.update(cx, |d, cx| {
                            if let Some(rules) = &mut d.blocking.rules {
                                rules.edit(key, text);
                            }
                            cx.notify();
                        });
                        check(&typed, &asked, key, cx);
                    }
                    FieldEvent::Submit => {
                        save_rules(&typed, &asked, cx);
                        typed.update(cx, |d, cx| {
                            d.blocking.focus = d.blocking.rules.as_ref().and_then(|rules| rules.below(key));
                            cx.notify();
                        });
                    }
                    FieldEvent::Blurred => save_rules(&typed, &asked, cx),
                    _ => {}
                },
                window,
                cx,
            );
            let problem = row.checked.as_ref().filter(|(rule, _)| *rule == row.text.trim()).map(|(_, problem)| problem.as_str());
            let said = match verdict(&row.text, problem) {
                Meaning::Empty => None,
                Meaning::Does(words) => Some((words, Role::TextSecondary)),
                Meaning::Wrong(words) => Some((words, Role::TextDanger)),
            };
            let (removed, told) = (data.clone(), model.clone());
            let remove = (!row.text.is_empty() || index + 1 < count).then(|| {
                IconButton::new(id("remove"), "Remove This Rule", "xmark")
                    .size(IconButtonSize::Small)
                    .tip(Some(TooltipSpec::new("Remove This Rule")))
                    .on_click(move |_, _, cx| {
                        removed.update(cx, |d, cx| {
                            if let Some(rules) = &mut d.blocking.rules {
                                rules.remove(key);
                            }
                            cx.notify();
                        });
                        save_rules(&removed, &told, cx);
                    })
            });
            div()
                .flex()
                .flex_col()
                .gap_t(Space::Xs)
                .py(pt(space::SM))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(pt(space::SM))
                        .child(div().flex_1().min_w_0().child(Field::new(field).mono(true)))
                        // The empty one keeps its field as wide as the others.
                        .child(div().w(pt(IconButtonSize::Small.side())).flex_none().children(remove)),
                )
                .children(said.map(|(words, tone)| {
                    div()
                        .id(id("said"))
                        .role(gpui::Role::Status)
                        .aria_label(SharedString::from(words.clone()))
                        .px(pt(space::MD))
                        .child(text(words, TextVariant::Label, Some(tone), &theme).font_weight(FontWeight(font::weight::REGULAR)))
                }))
                .into_any_element()
        })
        .collect();
    pane.group("rules", Some("Your rules"), Some("In the same format as uBlock Origin.".into()), rows, window, cx)
}

/// The lists added by address, as rows for "Filter lists".
pub fn list_rows(pane: &Pane, lists: &[OwnList]) -> Vec<AnyElement> {
    lists
        .iter()
        .map(|list| {
            let (data, model, url) = (pane.data.clone(), pane.model.clone(), list.url.clone());
            let title = if list.title.is_empty() { "Your list".to_owned() } else { list.title.clone() };
            let updated = (list.updated > 0.0).then(|| merlin_macos::dates::long_day(list.updated * 1000.0));
            FormRow::new(row_id(&list.url), title.clone())
                .detail(about_list(list, updated.as_deref()))
                .control(
                    Button::new(ElementId::Name(format!("settings-list-remove-{}", list.url).into()), "Remove")
                        .size(ButtonSize::Small)
                        .on_click(move |_, _, cx| {
                            let request = Request::AdblockRemoveList { url: url.clone() };
                            ask(&data, &model, request, |d, _| d.reload_prefs = true, cx);
                        }),
                )
                .into_any_element()
        })
        .collect()
}

/// The last row of "Filter lists": the button, or the address being typed.
pub fn add_list(pane: &Pane, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx).settings();
    let data = pane.data.clone();
    let Some(adding) = data.read(cx).blocking.adding.clone() else {
        return div()
            .py(pt(space::SM))
            .flex()
            .flex_row()
            .child(Button::new("settings-list-add", "Add a List…").size(ButtonSize::Small).on_click(move |_, _, cx| {
                data.update(cx, |d, cx| {
                    d.blocking.adding = Some(Adding { fresh: true, ..Adding::default() });
                    cx.notify();
                });
            }))
            .into_any_element();
    };
    if adding.fresh {
        data.update(cx, |d, _| {
            if let Some(adding) = &mut d.blocking.adding {
                adding.fresh = false;
            }
        });
    }
    let (typed, asked) = (data.clone(), pane.model.clone());
    let look = FieldLook {
        text: &adding.url,
        placeholder: "https://lists.example/filters.txt",
        label: "The list’s address".into(),
        focus: adding.fresh,
    };
    let field = row_field(
        "settings-list-address",
        look,
        move |event, text, cx| match event {
            FieldEvent::Changed => typed.update(cx, |d, cx| {
                if let Some(adding) = &mut d.blocking.adding {
                    text.clone_into(&mut adding.url);
                    adding.error = None;
                }
                cx.notify();
            }),
            FieldEvent::Submit => fetch(&typed, &asked, cx),
            _ => {}
        },
        window,
        cx,
    );
    let (add, model, cancel) = (data.clone(), pane.model.clone(), data);
    let busy = adding.busy;
    div()
        .flex()
        .flex_col()
        .gap_t(Space::Xs)
        .py(pt(space::SM))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(pt(space::SM))
                .child(div().flex_1().min_w_0().child(Field::new(field)))
                .when(busy, |row| row.child(spinner("settings-list-spinner", true)))
                .child(
                    Button::new("settings-list-fetch", "Add")
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Primary)
                        .disabled(busy || adding.url.trim().is_empty())
                        .on_click(move |_, _, cx| fetch(&add, &model, cx)),
                )
                .child(
                    Button::new("settings-list-cancel", "Cancel")
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Ghost)
                        .disabled(busy)
                        .on_click(move |_, _, cx| {
                            cancel.update(cx, |d, cx| {
                                d.blocking.adding = None;
                                cx.notify();
                            });
                        }),
                ),
        )
        .children(adding.error.map(|error| {
            div()
                .id("settings-list-error")
                .role(gpui::Role::Alert)
                .aria_label(SharedString::from(error.clone()))
                .px(pt(space::MD))
                .child(
                    text(error, TextVariant::Label, Some(Role::TextDanger), &theme)
                        .font_weight(FontWeight(font::weight::REGULAR)),
                )
        }))
        .into_any_element()
}

/// Downloads the list whose address was typed. Its failure is said there.
fn fetch(data: &Data, model: &Entity<WindowModel>, cx: &mut App) {
    let url = data.update(cx, |d, cx| {
        let adding = d.blocking.adding.as_mut().filter(|adding| !adding.busy && !adding.url.trim().is_empty())?;
        adding.busy = true;
        adding.error = None;
        cx.notify();
        Some(adding.url.trim().to_owned())
    });
    let Some(url) = url else { return };
    let answer = model.read(cx).engine().clone().request_within(
        &Request::AdblockAddList { url },
        merlin_protocol::client::ADD_LIST_TIMEOUT,
        cx,
    );
    let data = data.clone();
    cx.spawn(async move |cx| {
        let answer = answer.await;
        data.update(cx, |d, cx| {
            match answer {
                Ok(_) => {
                    d.blocking.adding = None;
                    d.reload_prefs = true;
                }
                Err(error) => {
                    if let Some(adding) = &mut d.blocking.adding {
                        adding.busy = false;
                        adding.error = Some(error.0);
                    }
                }
            }
            cx.notify();
        });
    })
    .detach();
}
