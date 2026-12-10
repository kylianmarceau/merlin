//! A small player at the foot of the sidebar, as Dia's is
//! (`tabs/MediaPlayer.tsx`), for media playing or paused in a tab you have
//! left: its track and site, and play, pause and skip as the page's own
//! controls would. Pressing it goes to the tab; its × puts it away until
//! that tab plays again. From an engine that doesn't describe media it
//! shows the sounding tab with its mute button instead.

use std::sync::Arc;

use gpui::{AnyElement, App, Entity, InteractiveElement, SharedString, Window, div, prelude::*};
use merlin_protocol::vocabulary::MediaAction;
use merlin_protocol::{Call, Tab};
use merlin_state::format::{display_host, tab_title};
use merlin_state::media_player::{keep_dismissed, media_playing, player_tab};
use merlin_theme::Role;
use merlin_theme::chrome::GlassState;
use merlin_theme::motion::presence;
use merlin_theme::tokens::geometry;
use merlin_ui::button::{IconButton, IconButtonSize};
use merlin_ui::favicon::Favicon;
use merlin_ui::motion::{use_eased, use_latest, use_presence};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, theme};
use merlin_ui::surface::{CONTROL_GLASS_STRENGTH, Panel, glass_fill};
use merlin_ui::tooltip::TooltipSpec;

use crate::model::WindowModel;

/// The player, when a tab you have left has media or sound.
pub fn media_player(model: &Entity<WindowModel>, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    // Media plays on in other spaces' tabs, so the player looks at every tab, not just the space's.
    let tab = model.update(cx, |model, _| {
        let state = model.state();
        let tabs: Vec<Arc<Tab>> = if state.all_tabs.is_empty() {
            model.snapshot().map(|s| s.tabs.clone()).unwrap_or_default()
        } else {
            state.all_tabs.clone()
        };
        let next = keep_dismissed(&model.media_dismissed, &tabs, &model.media_was);
        model.media_dismissed = next;
        model.media_was = tabs.iter().map(|t| (t.id.clone(), media_playing(t))).collect();
        let active = model.snapshot().and_then(|s| s.active_tab_id.clone());
        let recent = model.state().recent_tabs.clone();
        player_tab(&tabs, active.as_deref(), &recent, &model.media_dismissed).cloned()
    });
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

fn player(model: &Entity<WindowModel>, tab: &Arc<Tab>, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = theme(cx);
    let hovered = window.use_keyed_state("media-player-hovered", cx, |_, _| false);
    let over = *hovered.read(cx);
    let close_shown = use_eased("media-player-close", over, theme.reduce_motion, window, cx);
    let media = tab.media.clone();
    let page = tab_title(tab, "New Tab");
    let title = media.as_ref().map(|m| m.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| page.clone());
    let detail = media
        .as_ref()
        .map(|m| m.artist.clone())
        .filter(|a| !a.is_empty())
        .or_else(|| tab.display_host.clone())
        .unwrap_or_else(|| display_host(&tab.url));
    let playing = media_playing(tab);
    let artist = media.as_ref().filter(|m| !m.artist.is_empty()).map(|m| format!(", {}", m.artist)).unwrap_or_default();
    let label = format!("{title}{artist}, {} in {page}. Go to tab", if playing { "playing" } else { "paused" });
    let (icon_url, tone) = {
        let state = model.read(cx).state();
        let key = tab.favicon.as_deref().unwrap_or_default();
        (state.favicons.get(key).cloned(), state.icon_tones.get(key).copied())
    };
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
        .child(Favicon::new(tab.clone(), icon_url, tone))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                // Both lines fade at the end rather than being cut.
                .child(
                    div()
                        .type_style(TextVariant::Body)
                        .weight(Weight::Medium)
                        .tone(Role::TabTextActive, &theme)
                        .child(merlin_ui::fade::fade_text(title)),
                )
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
            let mut buttons = Vec::new();
            if media.can_previous {
                buttons.push(
                    IconButton::new("media-previous", "Previous track", "backward.fill")
                        .size(IconButtonSize::Small)
                        .tone(Role::IconSecondary)
                        .on_click(control(MediaAction::Previous))
                        .into_any_element(),
                );
            }
            let (label, symbol, action) = if media.playing {
                ("Pause", "pause.fill", MediaAction::Pause)
            } else {
                ("Play", "play.fill", MediaAction::Play)
            };
            buttons.push(
                IconButton::new("media-play", label, symbol)
                    .size(IconButtonSize::Small)
                    .tone(Role::IconPrimary)
                    .on_click(control(action))
                    .into_any_element(),
            );
            if media.can_next {
                buttons.push(
                    IconButton::new("media-next", "Next track", "forward.fill")
                        .size(IconButtonSize::Small)
                        .tone(Role::IconSecondary)
                        .on_click(control(MediaAction::Next))
                        .into_any_element(),
                );
            }
            buttons
        }
        None => {
            let muted = tab.muted == Some(true);
            let (model, tab_id) = (model.clone(), tab.id.clone());
            let mut button = IconButton::new(
                "media-mute",
                if muted { format!("Unmute {page}") } else { format!("Mute {page}") },
                if muted { "speaker.slash.fill" } else { "speaker.wave.2.fill" },
            )
            .size(IconButtonSize::Small)
            .tone(Role::IconSecondary)
            .tip(Some(TooltipSpec::new(if muted { "Unmute tab" } else { "Mute tab" })))
            .on_click(move |_, _, cx| {
                model.update(cx, |model, cx| {
                    model.mute_tab(tab_id.clone(), !muted, cx);
                });
            });
            if !muted {
                button =
                    button.art(merlin_ui::feedback::equaliser("media-equaliser", tab.audible, Role::IconSecondary, window, cx));
            }
            vec![button.into_any_element()]
        }
    };
    let dismiss = model.clone();
    let dismissed = tab.id.clone();
    // Its × keeps its place and shows on hover, as a tab's does.
    let close = div().opacity(close_shown as f32).when(over, |close| {
        close.child(IconButton::new("media-hide", "Hide player", "xmark").size(IconButtonSize::Small).tip(None).on_click(
            move |_, _, cx| {
                dismiss.update(cx, |model, cx| {
                    model.media_dismissed.insert(dismissed.clone());
                    cx.notify();
                });
            },
        ))
    });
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
    div()
        .id("media-player")
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .radius(Radius::Row)
        .min_h(pt(geometry::TAB_ROW + Space::Md.value()))
        .on_hover(move |over, _, cx| {
            watch.update(cx, |hovered, cx| {
                *hovered = *over;
                cx.notify();
            })
        })
        .children(backdrop)
        .child(go)
        .child(div().flex_none().flex().flex_row().items_center().pr(pt(Space::Xs.value())).children(controls).child(close))
        .into_any_element()
}
