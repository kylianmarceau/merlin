//! A small player at the foot of the sidebar, as Dia's is
//! (`tabs/MediaPlayer.tsx`), for media playing or paused in a tab you have
//! left: its track and site, and play, pause and skip as the page's own
//! controls would. Pressing it goes to the tab; its × puts it away until
//! that tab plays again. Pointed at, it opens upwards over the tabs with
//! the tab's sound and the tracks either side, and a title too long for it
//! scrolls. From an engine that doesn't describe media it shows the
//! sounding tab with its mute button instead.

use std::sync::Arc;

use gpui::{AnyElement, App, Entity, InteractiveElement, MouseButton, SharedString, Window, div, prelude::*};
use merlin_protocol::vocabulary::MediaAction;
use merlin_protocol::{Call, Tab};
use merlin_state::format::{display_host, tab_title};
use merlin_state::media_player::media_playing;
use merlin_theme::Role;
use merlin_theme::chrome::GlassState;
use merlin_theme::motion::{curve, duration, presence};
use merlin_theme::tokens::{geometry, space};
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::motion::{use_latest, use_presence, use_tween};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, theme};
use merlin_ui::surface::{CONTROL_GLASS_STRENGTH, Elevation, Panel, glass_fill};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;

/// How tall it is, closed.
const HEIGHT: f32 = geometry::TAB_ROW + space::MD;

/// The player, when a tab you have left has media or sound.
pub fn media_player(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let tab = model.update(cx, |model, _| model.player_tab());
    let reduce = theme(cx).reduce_motion;
    let progress = use_presence("media-player", tab.is_some(), presence::MEDIA_PLAYER, reduce, window, cx)?;
    // The tab stays on the card while it goes.
    let shown = use_latest("media-player-tab", tab, window, cx)?;
    let (opacity, shift, scale) = presence::MEDIA_PLAYER.style(progress, false);
    Some(
        div()
            .opacity(opacity as f32)
            .relative()
            .top(pt(shift as f32))
            .when(scale != 1.0, |card| card.scale(scale as f32))
            .child(player(model, &shown, window, cx))
            .into_any_element(),
    )
}

/// Whether the player is pointed at, and its last moment after.
#[derive(Default)]
struct Pointed {
    on: bool,
    leaving: Option<gpui::Task<()>>,
}

fn player(model: &Entity<WindowModel>, tab: &Arc<Tab>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let hovered = window.use_keyed_state("media-player-hovered", cx, |_, _| Pointed::default());
    // The keyboard reaches its buttons too, so it opens for that as well.
    let scope = window.use_keyed_state("media-player-scope", cx, |_, cx| cx.focus_handle()).read(cx).clone();
    let over = hovered.read(cx).on || (window.last_input_was_keyboard() && scope.contains_focused(window, cx));
    let media = tab.media.clone();
    let page = tab_title(tab, "New Tab");
    // Muted from here, it keeps its track's name, though it can't be paused.
    let kept = model.read(cx).media_player.muted_media(&tab.id).filter(|_| media.is_none()).cloned();
    let track = media.clone().or_else(|| kept.clone());
    let title = track.as_ref().map(|m| m.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| page.clone());
    let detail = track
        .as_ref()
        .map(|m| m.artist.clone())
        .filter(|a| !a.is_empty())
        .or_else(|| tab.display_host.clone())
        .unwrap_or_else(|| display_host(&tab.url));
    let playing = media_playing(tab);
    let artist = track.as_ref().filter(|m| !m.artist.is_empty()).map(|m| format!(", {}", m.artist)).unwrap_or_default();
    let sound = match (playing, kept.is_some()) {
        (_, true) => "muted",
        (true, _) => "playing",
        (false, _) => "paused",
    };
    let label = format!("{title}{artist}, {sound} in {page}. Go to tab");
    let favicon = crate::actions::tab_icon(model, tab, cx);
    let back = model.clone();
    let tab_id = tab.id.clone();
    let pressed = merlin_ui::style::color(theme.colors.get(Role::TabPressed));
    let go = div()
        .id("media-player-go")
        .role(gpui::Role::Button)
        .aria_label(SharedString::from(label))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(pt(Space::Sm.value() + Space::Hair.value()))
        .pl(pt(Space::Sm.value() + Space::Hair.value()))
        .py(pt(Space::Xs.value()))
        .radius(Radius::Row)
        .active(move |row| row.bg(pressed))
        .child(favicon)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                // Both lines fade at the end rather than being cut.
                .child(div().type_style(TextVariant::Body).weight(Weight::Medium).tone(Role::TabTextActive, &theme).child(
                    if theme.reduce_motion {
                        merlin_ui::fade::fade_text(title).into_any_element()
                    } else {
                        merlin_ui::fade::marquee("media-title", title, over).into_any_element()
                    },
                ))
                .child(
                    div()
                        .type_style(TextVariant::Caption)
                        .tone(Role::TextSecondary, &theme)
                        .child(merlin_ui::fade::fade_text(detail)),
                ),
        )
        .on_click(move |_, _, cx| {
            back.update(cx, |model, cx| {
                model.close_hover_card(cx);
                model.activate_tab(tab_id.clone(), cx);
            });
        });
    let control = |action: MediaAction| {
        let (model, tab_id) = (model.clone(), tab.id.clone());
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| {
                model.run(Call::TabsMedia { tab_id: tab_id.clone(), action }, cx);
            });
        }
    };
    let controls: Vec<AnyElement> = match &media {
        Some(media) => {
            let (label, symbol, action) = if media.playing {
                ("Pause", "pause.fill", MediaAction::Pause)
            } else {
                ("Play", "play.fill", MediaAction::Play)
            };
            vec![
                IconButton::new("media-play", label, symbol)
                    .size(IconButtonSize::Small)
                    .tone(Role::IconPrimary)
                    .on_click(control(action))
                    .into_any_element(),
            ]
        }
        None if kept.is_some() => Vec::new(),
        None => {
            let mut button = mute(model, tab, &page).size(IconButtonSize::Small);
            if tab.muted != Some(true) {
                button =
                    button.art(merlin_ui::feedback::equaliser("media-equaliser", tab.audible, Role::IconSecondary, window, cx));
            }
            vec![button.into_any_element()]
        }
    };
    // The tracks either side, the tab's sound and the ×, in a row above the
    // title: nothing in the title's own row moves as it's pointed at.
    let open = use_tween(
        "media-player-open",
        if over { 1.0 } else { 0.0 },
        duration::PLAYER_OPEN,
        curve::MOVE,
        theme.reduce_motion,
        window,
        cx,
    ) as f32;
    let skips = media.as_ref().map(|media| {
        [
            (media.can_previous, "media-previous", "Previous track", "backward.fill", MediaAction::Previous),
            (media.can_next, "media-next", "Next track", "forward.fill", MediaAction::Next),
        ]
        .into_iter()
        .filter(|(can, ..)| *can)
        .map(|(_, id, label, symbol, action)| IconButton::new(id, label, symbol).on_click(control(action)))
        .collect::<Vec<_>>()
    });
    let dismiss = model.clone();
    let dismissed = tab.id.clone();
    let close =
        IconButton::new("media-hide", "Hide player", "xmark").tone(Role::IconSecondary).tip(None).on_click(move |_, _, cx| {
            dismiss.update(cx, |model, cx| {
                model.media_player.dismiss(dismissed.clone());
                cx.notify();
            });
        });
    let more = div().flex_none().relative().h(pt(geometry::PLAYER_CONTROLS * open)).overflow_hidden().opacity(open).child(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(pt(geometry::PLAYER_CONTROLS))
            .pad_x(Space::Xs)
            .flex()
            .items_center()
            .children(skips.into_iter().flatten())
            .child(div().flex_1())
            .children(track.is_some().then(|| mute(model, tab, &page)))
            .child(close),
    );
    let watch = hovered.clone();
    let backdrop = if theme.glass.on {
        glass_fill(
            merlin_theme::tokens::radius::ROW,
            if over { GlassState::Lit } else { GlassState::Rest },
            None,
            None,
            CONTROL_GLASS_STRENGTH,
            &theme,
        )
    } else {
        Some(
            Panel::new()
                .fill(Role::TabActive)
                .radius(Radius::Row)
                .border(Some(Role::TabActiveBorder))
                .absolute()
                .inset_0()
                .into_any_element(),
        )
    };
    let row = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .h(pt(HEIGHT))
        .child(go)
        .child(div().flex_none().flex().flex_row().items_center().pr(pt(Space::Xs.value())).children(controls));
    let card = div()
        .id("media-player")
        .track_focus(&scope)
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .flex_col()
        .radius(Radius::Row)
        .on_hover(move |over, _, cx| {
            let over = *over;
            watch.update(cx, |pointed, cx| {
                pointed.leaving = None;
                if over {
                    pointed.on = true;
                } else {
                    // A pointer that slips off for a moment finds it open.
                    pointed.leaving = Some(cx.spawn(async move |pointed, cx| {
                        cx.background_executor().timer(duration::PLAYER_STAY).await;
                        let _ = pointed.update(cx, |pointed, cx| {
                            pointed.on = false;
                            cx.notify();
                        });
                    }));
                }
                cx.notify();
            })
        })
        // Open, it lies over the last tabs, which mustn't show through it.
        .when(open > 0.0, |card| {
            card.occlude().child(
                Panel::new()
                    .fill(Role::SurfacePopoverSolid)
                    .radius(Radius::Row)
                    .elevation(Elevation::Card)
                    .absolute()
                    .inset_0()
                    .opacity(open),
            )
        })
        .children(backdrop)
        // A click between its buttons leaves the keyboard with the page.
        .child(div().on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default()).child(more).child(row));
    // It opens upwards out of the room it always has.
    let card = if open > 0.0 { gpui::deferred(card).into_any_element() } else { card.into_any_element() };
    div().relative().h(pt(HEIGHT)).child(card).into_any_element()
}

/// The tab's sound, on or off.
fn mute(model: &Entity<WindowModel>, tab: &Arc<Tab>, page: &str) -> IconButton {
    let muted = tab.muted == Some(true);
    let (model, tab) = (model.clone(), tab.clone());
    IconButton::new(
        "media-mute",
        if muted { format!("Unmute {page}") } else { format!("Mute {page}") },
        if muted { "speaker.slash.fill" } else { "speaker.wave.2.fill" },
    )
    .tone(Role::IconSecondary)
    .tip(Some(TooltipSpec::new(if muted { "Unmute tab" } else { "Mute tab" })))
    .on_click(move |_, _, cx| {
        model.update(cx, |model, cx| {
            if !muted {
                model.media_player.muted(&tab);
            }
            model.mute_tab(tab.id.clone(), !muted, cx);
        });
    })
}
