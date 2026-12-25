//! Where the link under the pointer goes, at the foot of its page. It comes
//! once the pointer rests on a link, then glides from one to the next, its
//! width with it. It keeps out of the pointer's way in the other corner.

use std::sync::Arc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, ElementId, Entity, SharedString, Window, canvas, div, prelude::*};
use merlin_protocol::Tab;
use merlin_state::format::{display_host, left_to_right, split_address};
use merlin_theme::motion::{curve, duration, presence, spring};
use merlin_theme::tokens::geometry;
use merlin_theme::{Role, Theme};
use merlin_ui::icon::{IconSize, IconWeight, icon};
use merlin_ui::motion::{use_deadline, use_presence, use_spring, use_tween};
use merlin_ui::style::{Radius, Space, TextVariant, Tokens, Weight, pt, text, text_size_width, theme};
use merlin_ui::surface::{Elevation, Panel};

use crate::model::WindowModel;

/// A link's address, split at the end of its site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub tab_id: String,
    pub host: SharedString,
    pub rest: SharedString,
    /// It leads away from the page's site.
    pub away: bool,
    /// In the far corner, the pointer being over this one.
    pub aside: bool,
}

impl WindowModel {
    /// The pointer came to a link in a tab's page, or left it (`address` is
    /// empty).
    pub(crate) fn point_at_link(&mut self, tab_id: &str, address: &str, cx: &mut Context<Self>) {
        let told = !address.is_empty() && !address.starts_with("javascript:");
        if !told {
            if self.page_link.as_ref().is_some_and(|link| link.tab_id == tab_id) {
                self.page_link = None;
                cx.notify();
            }
            return;
        }
        let (host, rest) = split_address(address);
        let site = self.snapshot().and_then(|s| s.tabs.iter().find(|t| t.id == tab_id)).map(|tab| match &tab.display_host {
            Some(host) => host.trim_start_matches("www.").to_owned(),
            None => display_host(&tab.url),
        });
        let away = !host.is_empty() && site.is_some_and(|site| site != host.trim_start_matches("www."));
        let link = Link {
            tab_id: tab_id.to_owned(),
            host: left_to_right(host).into(),
            rest: rest.to_owned().into(),
            away,
            aside: self.pointer_in_corner(tab_id),
        };
        if self.page_link.as_ref() != Some(&link) {
            self.page_link = Some(link);
            cx.notify();
        }
    }

    /// The pointer is where the pill would be.
    fn pointer_in_corner(&self, tab_id: &str) -> bool {
        let Some(host) = self.host else { return false };
        let Some((_, page)) = self.state().panes.iter().find(|(id, _)| id == tab_id) else { return false };
        let (x, y) = merlin_macos::window_state::pointer(host);
        let reach = f64::from(geometry::LINK_PILL_TALL + 2.0 * Space::Md.value());
        x < page.x + f64::from(geometry::LINK_PILL) && y > page.y + page.height - reach
    }
}

/// What one corner's pill shows.
struct Corner {
    shown: Option<Link>,
    /// The last one, kept as it leaves.
    last: Option<Link>,
    /// The one before, fading under it.
    before: Option<Link>,
    changed: Instant,
    /// Times it has come; each starts at its own width.
    came: usize,
    /// The room there is for it.
    room: f32,
}

/// Both corners of a page's foot, `lift` above it.
pub fn link_pills(model: &Entity<WindowModel>, tab: &Arc<Tab>, lift: f32, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let reduce = theme(cx).reduce_motion;
    let lift = use_tween(
        ElementId::Name(format!("link-lift-{}", tab.id).into()),
        f64::from(lift),
        duration::BASE,
        curve::GLIDE,
        reduce,
        window,
        cx,
    ) as f32;
    let link = model.read(cx).page_link.clone().filter(|link| link.tab_id == tab.id);
    [false, true]
        .into_iter()
        .filter_map(|aside| corner(&tab.id, link.clone().filter(|link| link.aside == aside), aside, lift, window, cx))
        .collect()
}

fn corner(tab_id: &str, link: Option<Link>, aside: bool, lift: f32, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let theme = theme(cx);
    let reduce = theme.reduce_motion;
    let key = |part: &str| ElementId::Name(format!("link-{tab_id}-{aside}-{part}").into());
    let state = window.use_keyed_state(key("state"), cx, |_, _| Corner {
        shown: None,
        last: None,
        before: None,
        changed: Instant::now(),
        came: 0,
        room: 0.0,
    });
    let showing = state.read(cx).shown.is_some();
    let rested = use_deadline(key("rest"), link.is_some() && !showing, true, duration::LINK_REST, window, cx);
    let left = use_deadline(key("stay"), link.is_none() && showing, true, duration::LINK_STAY, window, cx);
    state.update(cx, |state, _| {
        if link.is_some() && (showing || rested) {
            if !showing {
                state.came += 1;
                (state.before, state.last) = (None, None);
            }
            if state.last != link {
                state.before = state.last.take();
                state.changed = Instant::now();
                state.last.clone_from(&link);
            }
            state.shown = link;
        } else if left {
            state.shown = None;
        }
    });
    let open = state.read(cx).shown.is_some();
    let there = use_presence(key("there"), open, presence::LINK, reduce, window, cx)?;
    let (seen, shift, scale) = presence::LINK.style(there, false);
    let read = state.read(cx);
    let link = read.last.clone()?;
    let (before, since, came, room) = (read.before.clone(), read.changed.elapsed(), read.came, read.room);
    let fade = if reduce { 1.0 } else { (since.as_secs_f64() / duration::BASE.as_secs_f64()).min(1.0) };
    if fade < 1.0 && before.is_some() {
        window.request_animation_frame();
    }
    let most = if room > 0.0 { room.min(geometry::LINK_PILL) } else { geometry::LINK_PILL };
    let wide = |link: &Link, window: &Window| natural(link, window).min(most);
    let to = wide(&link, window);
    let width = use_spring(ElementId::from((key("width"), format!("{came}"))), spring::SNAPPY, f64::from(to), reduce, window, cx);
    let said = left_to_right(&format!("{}{}", link.host.trim_start_matches('\u{200E}'), link.rest));
    // The site stays put from one of its pages to the next.
    let before = before.filter(|_| fade < 1.0);
    let coming = if before.is_some() { fade as f32 } else { 1.0 };
    let same = before.as_ref().is_some_and(|before| before.host == link.host);
    let old = before.map(|before| {
        let wide = wide(&before, window);
        words(&before, wide, if same { 0.0 } else { 1.0 - coming }, 1.0 - coming, &theme, window, cx)
    });
    let new = words(&link, to, if same { 1.0 } else { coming }, coming, &theme, window, cx);
    // Solid on glass too: small text over any page has to be read at a glance.
    let pill = Panel::new()
        .fill(Role::SurfacePopoverSolid)
        .radius(Radius::Control)
        .elevation(Elevation::Menu)
        .border(Some(Role::SurfaceBorder))
        .relative()
        .w(pt(width as f32))
        .h(pt(geometry::LINK_PILL_TALL))
        .overflow_hidden()
        .children(old)
        .child(new);
    let measured = canvas(
        move |bounds, _, cx| {
            let room = f32::from(bounds.size.width);
            if state.read(cx).room != room {
                state.update(cx, |state, cx| {
                    state.room = room;
                    cx.notify();
                });
            }
        },
        |_, (), _, _| {},
    );
    Some(
        div()
            .absolute()
            .left(pt(Space::Md.value()))
            .right(pt(Space::Md.value()))
            .bottom(pt(Space::Md.value() + lift))
            .flex()
            .flex_row()
            .when(aside, |foot| foot.justify_end())
            .child(measured.absolute().inset_0())
            .child(
                div()
                    .id("link-address")
                    .role(gpui::Role::Status)
                    .aria_label(said)
                    .relative()
                    .top(pt(shift as f32))
                    .opacity(seen as f32)
                    .scale(scale as f32)
                    .child(pill),
            )
            .into_any_element(),
    )
}

/// How wide a link's whole address is, with the room around it.
fn natural(link: &Link, window: &Window) -> f32 {
    let size = TextVariant::Caption.style().size;
    let width = |words: &SharedString, weight| text_size_width(words, TextVariant::Caption, weight, size, window);
    let arrow = if link.away { Space::Xs.value() + geometry::CHEVRON } else { 0.0 };
    // A point to spare, so a rounded width never cuts the last letter.
    (2.0 * Space::Md.value() + width(&link.host, Weight::Semibold) + width(&link.rest, Weight::Regular) + arrow + 1.0).ceil()
}

/// An address in the pill, with how strongly its site and the rest show.
fn words(link: &Link, width: f32, host: f32, rest: f32, theme: &Theme, window: &mut Window, cx: &mut App) -> gpui::Div {
    let arrow = link.away.then(|| {
        let arrow = icon("arrow.up.right", Role::IconSecondary, IconSize::Chevron, IconWeight::Medium, theme, window, cx);
        div().flex_none().pl(pt(Space::Xs.value())).opacity(rest).child(arrow)
    });
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(pt(width))
        .flex()
        .flex_row()
        .items_center()
        .pad_x(Space::Md)
        .child(
            text(link.host.clone(), TextVariant::Caption, Some(Role::TextPrimary), theme)
                .weight(Weight::Semibold)
                .opacity(host)
                .whitespace_nowrap()
                .min_w_0()
                .truncate(),
        )
        .child(
            text(link.rest.clone(), TextVariant::Caption, Some(Role::TextSecondary), theme)
                .opacity(rest)
                .whitespace_nowrap()
                .flex_1()
                .min_w_0()
                .truncate(),
        )
        .children(arrow)
}
