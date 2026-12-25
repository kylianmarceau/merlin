//! Control-Tab's cards, in the order chosen at the start of the gesture.
//! Render the selection immediately, even while the previews are loading.
//! One ring glides from card to card.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui::{AnyElement, App, ClickEvent, ImageSource, ObjectFit, RenderImage, StyledImage, Window, div, img, prelude::*};
use merlin_protocol::TabSwitcher;
use merlin_state::BrowserState;
use merlin_state::favicon::data_url_bytes;
use merlin_state::format::tab_title;
use merlin_theme::chrome::{GlassRole, panel_theme};
use merlin_theme::tokens::{font, geometry, space};
use merlin_theme::{Role, Theme};

use crate::favicon::Favicon;
use crate::highlight::{Highlight, Wash};
use crate::style::{Radius, Space, TextVariant, Tokens, Weight, color, pt, text};
use crate::surface::{Elevation, Panel};

const PER_ROW: usize = 5;
const SHOWN_MAX: usize = 15;

/// Visible indices are absolute: a click on the last card of 500 must
/// select tab 499, even when the window only fits four cards.
#[derive(Debug)]
pub struct Grid {
    pub shown: Range<usize>,
    columns: usize,
    card_width: f32,
    thumb_height: f32,
}

impl Grid {
    pub fn new(width: f32, height: f32, count: usize, selected: usize) -> Self {
        let inset = 2.0 * (space::MD + geometry::HAIRLINE);
        let width = (width * 0.94).floor() - inset;
        let height = height - inset - font::line::LABEL - 3.0 * space::SM;
        let label = font::line::LABEL.max(geometry::FAVICON) + 3.0 * space::XS + 2.0 * geometry::FOCUS_RING;
        let card_width = width.clamp(1.0, geometry::SWITCHER_CARD);
        let thumb_height = (height - label).clamp(1.0, geometry::SWITCHER_THUMB);
        let fit = |area: f32, card: f32| ((area + space::SM) / (card + space::SM)).floor().max(1.0) as usize;
        let columns = fit(width, card_width).min(PER_ROW);
        let rows = fit(height, thumb_height + label);
        let capacity = (columns * rows).min(SHOWN_MAX).min(count);
        let first = selected.saturating_sub(capacity / 2).min(count - capacity);
        Self { shown: first..first + capacity, columns, card_width, thumb_height }
    }
}

/// Chromium's last captured JPEG, at most a Retina card in memory.
/// Decoding and scaling run on the background executor.
pub fn thumbnail(url: &str) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory_with_format(&data_url_bytes(url)?, image::ImageFormat::Jpeg).ok()?;
    let pixels = card_pixels(image);
    crate::artwork::bitmap(pixels.width(), pixels.height(), pixels.into_raw())
}

fn card_pixels(image: image::DynamicImage) -> image::RgbaImage {
    let width = (geometry::SWITCHER_CARD * 2.0) as u32;
    let height = (geometry::SWITCHER_THUMB * 2.0) as u32;
    // A native still already fits. Video frames and older captures may
    // still require resizing. Leave small images at their native resolution.
    let mut pixels = if image.width() <= width && image.height() <= height {
        image.into_rgba8()
    } else {
        image.thumbnail(width, height).into_rgba8()
    };
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI draws BGRA.
    }
    pixels
}

/// A press outside cancels. GPUI delivers Control-click as a right click
/// on macOS, so both click paths work while the modifier is held.
#[allow(clippy::too_many_arguments, reason = "what the switcher shows, and where")]
pub fn overlay(
    state: &BrowserState,
    switcher: &TabSwitcher,
    grid: Grid,
    images: &HashMap<String, Option<Arc<RenderImage>>>,
    favicon: impl Fn(&Arc<merlin_protocol::Tab>) -> Favicon,
    choose: impl Fn(Option<usize>, &mut App) + Clone + 'static,
    ring: &Highlight,
    theme: &Theme,
) -> AnyElement {
    let theme = &panel_theme(theme);
    let label = if switcher.recent { "Recent tabs" } else { "Tabs" };
    let click = |index| {
        let choose = choose.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| choose(index, cx)
    };
    let mut body = div()
        .flex()
        .flex_col()
        .pad(Space::Md)
        .gap_t(Space::Sm)
        .child(text(label, TextVariant::Label, Some(Role::TextSecondary), theme).weight(Weight::Semibold));
    for (row, ids) in switcher.tabs[grid.shown.clone()].chunks(grid.columns).enumerate() {
        let mut line = div().flex().flex_row().gap_t(Space::Sm);
        for (col, id) in ids.iter().enumerate() {
            // A switch can cross spaces, including tabs outside the current sidebar.
            let Some(tab) = state.all_tabs().iter().find(|t| t.id == *id) else { continue };
            let index = grid.shown.start + row * grid.columns + col;
            let selected = switcher.selected as usize == index;
            let icon = || favicon(tab);
            let preview = match images.get(id) {
                Some(Some(image)) => {
                    // The parent's overflow mask is rectangular. Round the
                    // image itself to match the empty preview underneath.
                    img(ImageSource::Render(image.clone()))
                        .size_full()
                        .radius(Radius::Sm)
                        .object_fit(ObjectFit::Cover)
                        .into_any_element()
                }
                _ => icon().large(true).into_any_element(),
            };
            let title = tab_title(tab, "New Tab");
            let hover = color(theme.colors.get(Role::FillHover));
            let select = click(Some(index));
            line = line.child(
                div()
                    .id(("switcher-tab", index))
                    .role(gpui::Role::Tab)
                    .aria_label(title.clone())
                    .aria_selected(selected)
                    .flex_none()
                    .w(pt(grid.card_width))
                    .flex()
                    .flex_col()
                    .gap_t(Space::Xs)
                    .radius(Radius::Field)
                    .relative()
                    .children(selected.then(|| ring.mark()))
                    // The ring's room.
                    .p(pt(space::XS + geometry::FOCUS_RING))
                    .when(!selected, |card| card.hover(move |card| card.bg(hover)))
                    .on_click(select.clone())
                    .on_aux_click(select)
                    .child(
                        div()
                            .h(pt(grid.thumb_height))
                            .radius(Radius::Sm)
                            .overflow_hidden()
                            .fill(Role::FillControl, theme)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(preview),
                    )
                    .child(
                        div().flex().flex_row().items_center().gap_t(Space::Xs).child(icon()).child(
                            text(title, TextVariant::Label, None, theme)
                                .weight(if selected { Weight::Semibold } else { Weight::Regular })
                                .min_w_0()
                                .truncate(),
                        ),
                    ),
            );
        }
        body = body.child(line);
    }
    let cancel = click(None);
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("switcher-scrim")
                .role(gpui::Role::Button)
                .aria_label("Cancel tab switch")
                .absolute()
                .inset_0()
                .fill(Role::Scrim, theme)
                .occlude()
                .on_click(cancel.clone())
                .on_aux_click(cancel)
                // A synthetic click at the scrim's centre would hit a card.
                .on_a11y_action(gpui::accesskit::Action::Click, move |_, _, cx| choose(None, cx)),
        )
        .child(div().id("tab-switcher").role(gpui::Role::Dialog).aria_label(label).occlude().child(
            Panel::new().glass(GlassRole::Command).fill(Role::SurfacePalette).elevation(Elevation::Dialog).child(
                body.relative().child(ring.wash(
                    Wash::Ring(geometry::FOCUS_RING as u8),
                    Role::PaletteSelected,
                    Radius::Field,
                    theme,
                )),
            ),
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_pixels_keep_the_native_buffer_and_fit_older_previews() {
        let small = image::RgbaImage::from_pixel(120, 80, image::Rgba([1, 2, 3, 255]));
        let buffer = small.as_ptr();
        let pixels = card_pixels(image::DynamicImage::ImageRgba8(small));
        assert_eq!(pixels.dimensions(), (120, 80));
        assert_eq!(pixels.as_ptr(), buffer);
        assert_eq!(pixels.get_pixel(0, 0).0, [3, 2, 1, 255]);
        let wide = card_pixels(image::DynamicImage::new_rgb8(704, 360));
        let tall = card_pixels(image::DynamicImage::new_rgb8(360, 880));
        assert_eq!(wide.dimensions(), (352, 180));
        assert_eq!(tall.dimensions(), (90, 220));
    }

    #[test]
    fn large_windows_show_up_to_fifteen_cards_centered_on_the_selection() {
        let grid = |selected| Grid::new(1200.0, 900.0, 500, selected);
        assert_eq!(grid(1).columns, 5);
        assert_eq!(grid(1).shown, 0..15);
        assert_eq!(grid(8).shown, 1..16);
        assert_eq!(grid(499).shown, 485..500);
        assert_eq!(Grid::new(1200.0, 900.0, 3, 2).shown, 0..3);
    }

    #[test]
    fn small_windows_keep_the_selection_in_view() {
        let compact = Grid::new(600.0, 400.0, 500, 499);
        assert_eq!(compact.columns, 2);
        assert_eq!(compact.shown, 496..500);
        let tiny = Grid::new(180.0, 160.0, 500, 212);
        assert_eq!(tiny.shown, 212..213);
        assert!(tiny.card_width < geometry::SWITCHER_CARD);
        assert!(tiny.thumb_height < geometry::SWITCHER_THUMB);
    }
}
