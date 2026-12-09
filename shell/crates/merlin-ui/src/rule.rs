//! Dividers (`Divider.tsx`) and key caps (`KeyCap.tsx`).

use gpui::{div, prelude::*, App, SharedString, Window};
use merlin_theme::tokens::{font, geometry};
use merlin_theme::Role;

use crate::style::{color, pt, text, theme, Radius, Space, TextVariant, Tokens};

/// A hairline across (or, `vertical`, down) its container.
#[derive(IntoElement, Clone, Copy, Debug)]
pub struct Divider {
    vertical: bool,
    tone: Role,
    inset: Space,
}

impl Divider {
    pub fn horizontal() -> Self {
        Self { vertical: false, tone: Role::BorderSubtle, inset: Space::None }
    }
    pub fn vertical() -> Self {
        Self { vertical: true, ..Self::horizontal() }
    }
    pub fn tone(mut self, tone: Role) -> Self {
        self.tone = tone;
        self
    }
    pub fn inset(mut self, inset: Space) -> Self {
        self.inset = inset;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let line = div().flex_none().self_stretch().bg(color(theme.colors.get(self.tone)));
        if self.vertical {
            line.w(pt(geometry::HAIRLINE)).margin_y(self.inset)
        } else {
            line.h(pt(geometry::HAIRLINE)).margin_x(self.inset)
        }
    }
}

/// A dashed hairline across its container, as Ardia draws under its Top
/// Apps tiles.
#[derive(IntoElement, Clone, Copy, Debug)]
pub struct DashedRule {
    tone: Role,
    inset: Space,
}

impl DashedRule {
    pub fn new() -> Self {
        Self { tone: Role::SidebarRule, inset: Space::None }
    }
    pub fn tone(mut self, tone: Role) -> Self {
        self.tone = tone;
        self
    }
    pub fn inset(mut self, inset: Space) -> Self {
        self.inset = inset;
        self
    }
}

impl Default for DashedRule {
    fn default() -> Self {
        Self::new()
    }
}

/// How many dashes fit in `width`.
pub fn dash_count(width: f32) -> usize {
    ((width + geometry::RULE_GAP) / (geometry::RULE_DASH + geometry::RULE_GAP)).floor().max(0.0) as usize
}

/// Dashes for the widest window; the row clips what doesn't fit, so no
/// layout pass is needed to count them.
const MOST_DASHES: f32 = 4096.0;

impl RenderOnce for DashedRule {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let dash = color(theme.colors.get(self.tone));
        div()
            .flex_none()
            .h(pt(geometry::HAIRLINE))
            .self_stretch()
            .margin_x(self.inset)
            .flex()
            .flex_row()
            .gap(pt(geometry::RULE_GAP))
            .overflow_hidden()
            .children((0..dash_count(MOST_DASHES)).map(move |_| div().flex_none().w(pt(geometry::RULE_DASH)).h_full().bg(dash)))
    }
}

/// A keyboard shortcut, drawn as a key.
#[derive(IntoElement, Clone, Debug)]
pub struct KeyCap(pub SharedString);

impl RenderOnce for KeyCap {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        div()
            .flex_none()
            .min_w(pt(geometry::KEYCAP))
            .h(pt(geometry::KEYCAP))
            .pad_x(Space::Xs)
            .radius(Radius::Xs)
            .flex()
            .items_center()
            .justify_center()
            .fill(Role::KeycapFill, &theme)
            .border(pt(geometry::HAIRLINE))
            .border_color(color(theme.colors.get(Role::KeycapBorder)))
            .child(
                text(self.0, TextVariant::Caption, Some(Role::KeycapText), &theme)
                    .font_weight(gpui::FontWeight(font::weight::SEMIBOLD)),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts_dashes_as_the_react_rule_does() {
        // floor((width + gap) / (dash + gap)) with 3 pt dashes and gaps.
        assert_eq!(super::dash_count(0.0), 0);
        assert_eq!(super::dash_count(3.0), 1);
        assert_eq!(super::dash_count(8.0), 1);
        assert_eq!(super::dash_count(9.0), 2);
    }
}
