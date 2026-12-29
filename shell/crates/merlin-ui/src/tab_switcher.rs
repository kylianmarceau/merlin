//! Control-Tab's panel: the address panel's sheet with every open tab in it,
//! in the order chosen at the start of the gesture. They are cards five to a
//! row, or rows one under the other. The selection is drawn at once, even
//! while the pictures are loading.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui::{AnyElement, App, Bounds, ClickEvent, Div, RenderImage, Window, canvas, div, point, prelude::*, size};
use merlin_protocol::{Tab, TabSwitcher};
use merlin_state::BrowserState;
use merlin_state::favicon::data_url_bytes;
use merlin_state::format::tab_title;
use merlin_state::prefs::CtrlTabLayout;
use merlin_theme::chrome::{GlassRole, address_theme, panel_tile};
use merlin_theme::tokens::tab_switcher::{COLUMN_GAP, GAP, SHAPE, card, row};
use merlin_theme::tokens::{address_panel, font, geometry};
use merlin_theme::{Role, Theme};

use crate::favicon::Favicon;
use crate::highlight::Highlight;
use crate::leaving::Ghost;
use crate::style::{Radius, TextVariant, ThemeScope, Tokens, Weight, color, pt, text};
use crate::surface::{Elevation, PopoverSurface};

/// Round what is in the panel, both sides together.
const INSETS: f32 = 2.0 * address_panel::INSET;

/// Where the tabs go, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Every tab. Only where a window can't hold them all is it the part
    /// with the selection, and indices stay absolute: a click on the last
    /// card of 500 must select tab 499.
    pub shown: Range<usize>,
    kind: CtrlTabLayout,
    /// How many there are to a line: a row of cards, or a column of rows.
    line: usize,
    cell: (f32, f32),
    picture: (f32, f32),
}

impl Layout {
    /// `count` tabs in a window of `width` by `height`.
    pub fn new(kind: CtrlTabLayout, (width, height): (f32, f32), count: usize, selected: usize) -> Self {
        match kind {
            CtrlTabLayout::Grid => Self::grid(width, height, count, selected),
            CtrlTabLayout::Vertical => Self::vertical(width, height, count, selected),
        }
    }

    /// Cards shrink a little as tabs are added, then the panel gets taller,
    /// then pictures get flatter; only after that do rows get longer.
    fn grid(width: f32, height: f32, count: usize, selected: usize) -> Self {
        const SIDES: f32 = 2.0 * card::INSET;
        const UNDER: f32 = card::INSET + card::TITLE_GAP + font::line::LABEL + card::FOOT;
        const STEP: f32 = 0.02;
        let across = |columns: usize| {
            let cell = (width * card::ACROSS - INSETS + GAP) / columns as f32 - GAP;
            (cell - SIDES).floor().clamp(1.0, card::PICTURE)
        };
        let down = |rows: usize, share: f32| ((height * share - INSETS + GAP) / rows as f32 - GAP - UNDER).floor();
        let (first, last) = card::DOWN;
        let mut columns = card::PER_ROW.min(count).max(1);
        while columns > 1 && across(columns) < card::COMFORTABLE {
            columns -= 1;
        }
        let (wide, rows) = (across(columns), count.div_ceil(columns));
        let steps = ((last - first) / STEP).round() as usize;
        let whole = (0..=steps)
            .map(|step| (down(rows, first + STEP * step as f32) / SHAPE).min(wide).floor())
            .find(|picture| *picture >= wide.min(card::PICTURE * card::SHRINKS));
        let (picture, rows) = if let Some(picture) = whole {
            ((picture, (picture * SHAPE).round()), rows)
        } else {
            while down(count.div_ceil(columns), last) < card::FLAT && across(columns + 1) >= card::NARROW {
                columns += 1;
            }
            let most = (height * last - INSETS + GAP) / (card::LEAST + UNDER + GAP);
            let rows = count.div_ceil(columns).min(most.max(1.0) as usize);
            let wide = across(columns);
            ((wide, down(rows, last).min((wide * SHAPE).round()).max(1.0)), rows)
        };
        Self {
            shown: part(columns * rows, count, selected),
            kind: CtrlTabLayout::Grid,
            line: columns,
            cell: (picture.0 + SIDES, picture.1 + UNDER),
            picture,
        }
    }

    /// One column, whose rows get shorter before a second starts beside it.
    fn vertical(width: f32, height: f32, count: usize, selected: usize) -> Self {
        let room = height * row::DOWN - INSETS + GAP;
        let breadth = width * row::ACROSS - INSETS + COLUMN_GAP;
        let fit = |room: f32, each: f32| (room / each).max(1.0) as usize;
        let most = fit(breadth, row::NARROW + COLUMN_GAP);
        let columns = count.div_ceil(fit(room, address_panel::ROW + GAP)).clamp(1, most);
        let line = count.div_ceil(columns).min(fit(room, address_panel::ROW + GAP)).max(1);
        let tall = (room / line as f32 - GAP).floor().clamp(1.0, row::HEIGHT);
        let picture = (tall - 2.0 * row::INSET).max(1.0);
        Self {
            shown: part(columns * line, count, selected),
            kind: CtrlTabLayout::Vertical,
            line,
            cell: ((breadth / columns as f32 - COLUMN_GAP).floor().clamp(1.0, row::WIDTH), tall),
            picture: ((picture / SHAPE).round(), picture),
        }
    }

    /// How wide a page's picture is drawn.
    pub const fn picture_width(&self) -> f32 {
        self.picture.0
    }
}

/// The part of `count` tabs that has the selection, `room` at a time. Within
/// it the cards keep still and only the highlight moves.
fn part(room: usize, count: usize, selected: usize) -> Range<usize> {
    let room = room.clamp(1, count.max(1));
    let first = (selected / room * room).min(count.saturating_sub(room));
    first..(first + room).min(count)
}

/// Chromium's last captured JPEG, for a picture `width` points wide: at most
/// a Retina card in memory. Decoding and scaling run on the background
/// executor.
pub fn thumbnail(url: &str, width: f32) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory_with_format(&data_url_bytes(url)?, image::ImageFormat::Jpeg).ok()?;
    let pixels = card_pixels(image, (width * 2.0).ceil() as u32);
    crate::artwork::bitmap(pixels.width(), pixels.height(), pixels.into_raw())
}

/// The top of the page, no taller than a picture ever is and no wider than
/// `width`. One that already fits keeps its pixels.
fn card_pixels(mut image: image::DynamicImage, width: u32) -> image::RgbaImage {
    let tall = ((image.width() as f32 * SHAPE).ceil() as u32).max(1);
    if image.height() > tall {
        image = image.crop_imm(0, 0, image.width(), tall);
    }
    if image.width() > width {
        image = image.thumbnail(width, image.height());
    }
    let mut pixels = image.into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI draws BGRA.
    }
    pixels
}

/// A page's picture over all of the `relative` slot it is put in, cut off at
/// the bottom where the slot is flatter: a page is known by its top.
fn page_picture(image: Arc<RenderImage>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |slot, (), window, _| {
            let pixels = image.size(0).map(|side| f32::from(u16::try_from(side.0).unwrap_or(u16::MAX)));
            let scale = (slot.size.width / pixels.width.max(1.0)).max(slot.size.height / pixels.height.max(1.0));
            let drawn = size(scale * pixels.width, scale * pixels.height);
            let from = point(slot.center().x - drawn.width / 2.0, slot.top());
            let corners = pt(Radius::Control.value()).into();
            let _ = window.paint_image(slot, Bounds::new(from, drawn), corners, image, 0, false);
        },
    )
    .absolute()
    .inset_0()
}

/// The panel in the middle of the window, `shown` of the way in, or on its
/// way out once `leaving`. A press outside cancels. GPUI delivers
/// Control-click as a right click on macOS, so both click paths work while
/// the modifier is held.
#[allow(clippy::too_many_arguments, reason = "what the switcher shows, and where")]
pub fn overlay(
    state: &BrowserState,
    switcher: &TabSwitcher,
    layout: &Layout,
    images: &HashMap<String, Option<Arc<RenderImage>>>,
    favicon: impl Fn(&Arc<Tab>) -> Favicon,
    choose: impl Fn(Option<usize>, &mut App) + Clone + 'static,
    highlight: &Highlight,
    (shown, leaving): (f32, bool),
    theme: &Theme,
) -> AnyElement {
    let theme = address_theme(theme);
    let click = |index| {
        let choose = choose.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| choose(index, cx)
    };
    let cell = |index: usize, tab: &Arc<Tab>| {
        let selected = switcher.selected as usize == index;
        let title = tab_title(tab, "New Tab");
        let ink = if selected { Role::SuggestionSelectedText } else { Role::TextPrimary };
        let words = |variant, gap| {
            // The same weight chosen or not, so no title moves.
            let title = text(title.clone(), variant, Some(ink), &theme).weight(Weight::Regular).min_w_0().truncate();
            div().min_w_0().flex().flex_row().items_center().gap(pt(gap)).child(favicon(tab)).child(title)
        };
        let picture = picture(layout.picture, images.get(&tab.id).cloned().flatten(), favicon(tab), &theme);
        let hover = color(theme.colors.get(Role::RowHover));
        let select = click(Some(index));
        div()
            .id(("switcher-tab", index))
            .role(gpui::Role::Tab)
            .aria_label(title.clone())
            .aria_selected(selected)
            .relative()
            .flex_none()
            .flex()
            .w(pt(layout.cell.0))
            .h(pt(layout.cell.1))
            .radius(Radius::Panel)
            .children(selected.then(|| highlight.mark()))
            .when(!selected, |cell| cell.hover(move |cell| cell.bg(hover)))
            .on_click(select.clone())
            .on_aux_click(select)
            .map(|cell| match layout.kind {
                CtrlTabLayout::Grid => cell
                    .flex_col()
                    .px(pt(card::INSET))
                    .pt(pt(card::INSET))
                    .gap(pt(card::TITLE_GAP))
                    .child(picture)
                    .child(words(TextVariant::Label, card::TITLE_GAP)),
                CtrlTabLayout::Vertical => cell
                    .flex_row()
                    .items_center()
                    .pl(pt(row::INSET))
                    .pr(pt(row::END))
                    .gap(pt(row::PICTURE_GAP))
                    .child(picture)
                    .child(words(TextVariant::Row, row::TITLE_GAP).flex_1()),
            })
    };
    let lines = switcher.tabs[layout.shown.clone()].chunks(layout.line).enumerate().map(|(nth, ids)| {
        let first = layout.shown.start + nth * layout.line;
        // A switch can cross spaces, including tabs outside the current sidebar.
        let tabs = ids.iter().map(|id| state.all_tabs().iter().find(|tab| tab.id == *id));
        let cells = tabs.enumerate().filter_map(|(at, tab)| Some(cell(first + at, tab?)));
        let line = div().flex().gap(pt(GAP));
        match layout.kind {
            CtrlTabLayout::Grid => line.flex_row(),
            CtrlTabLayout::Vertical => line.flex_col(),
        }
        .children(cells)
    });
    let sheet = div()
        .relative()
        .flex()
        .map(|sheet| match layout.kind {
            CtrlTabLayout::Grid => sheet.flex_col().gap(pt(GAP)),
            CtrlTabLayout::Vertical => sheet.flex_row().gap(pt(COLUMN_GAP)),
        })
        .child(highlight.wash(Role::SuggestionSelected, Radius::Panel, &theme))
        .children(lines);
    let surface = PopoverSurface::new().role(GlassRole::Command).elevation(Elevation::Menu).radius(address_panel::RADIUS);
    let panel = div()
        .id("tab-switcher")
        .role(gpui::Role::Dialog)
        .aria_label(if switcher.recent { "Recent tabs" } else { "Tabs" })
        .relative()
        .occlude()
        .p(pt(address_panel::INSET))
        .opacity(shown)
        .child(surface)
        .child(sheet);
    let cancel = click(None);
    let outside = div()
        .id("switcher-outside")
        .role(gpui::Role::Button)
        .aria_label("Cancel tab switch")
        .absolute()
        .inset_0()
        .occlude()
        .on_click(cancel.clone())
        .on_aux_click(cancel)
        // A synthetic click at its centre would hit a card.
        .on_a11y_action(gpui::accesskit::Action::Click, move |_, _, cx| choose(None, cx));
    let overlay = div()
        .id("switcher-overlay")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .aria_hidden(leaving)
        .child(outside)
        .child(ThemeScope::new(theme, panel));
    Ghost::new(leaving, overlay).into_any_element()
}

/// The page as it last looked, or its icon on a plain tile until a picture
/// comes, and where there is none.
fn picture((width, height): (f32, f32), image: Option<Arc<RenderImage>>, icon: Favicon, theme: &Theme) -> Div {
    let slot = div().relative().flex_none().w(pt(width)).h(pt(height)).radius(Radius::Control);
    let slot = match image {
        Some(image) => slot.child(page_picture(image)),
        None => slot.bg(color(panel_tile(theme).rest)).flex().items_center().justify_center().child(icon.large(true)),
    };
    // A white page would run into light glass.
    let edge = color(theme.colors.get(Role::SurfaceBorder));
    slot.child(div().absolute().inset_0().radius(Radius::Control).border(pt(geometry::HAIRLINE / 2.0)).border_color(edge))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: (f32, f32) = (1440.0, 860.0);

    /// The size of the panel round the tabs it shows.
    fn panel(layout: &Layout) -> (f32, f32) {
        let lines = layout.shown.len().div_ceil(layout.line);
        let along = |cells: usize, side: f32, gap: f32| cells as f32 * (side + gap) - gap + INSETS;
        let line = layout.line.min(layout.shown.len());
        match layout.kind {
            CtrlTabLayout::Grid => (along(line, layout.cell.0, GAP), along(lines, layout.cell.1, GAP)),
            CtrlTabLayout::Vertical => (along(lines, layout.cell.0, COLUMN_GAP), along(line, layout.cell.1, GAP)),
        }
    }

    #[test]
    fn card_pixels_keep_the_native_buffer_and_the_top_of_older_previews() {
        let small = image::RgbaImage::from_pixel(120, 75, image::Rgba([1, 2, 3, 255]));
        let buffer = small.as_ptr();
        let pixels = card_pixels(image::DynamicImage::ImageRgba8(small), 320);
        assert_eq!(pixels.dimensions(), (120, 75));
        assert_eq!(pixels.as_ptr(), buffer);
        assert_eq!(pixels.get_pixel(0, 0).0, [3, 2, 1, 255]);
        assert_eq!(card_pixels(image::DynamicImage::new_rgb8(704, 360), 320).dimensions(), (320, 164));
        // A tall window's: its top, in white here, and none of what is under.
        let tall = image::RgbImage::from_fn(360, 880, |_, y| image::Rgb([if y < 225 { 255 } else { 0 }; 3]));
        let tall = card_pixels(image::DynamicImage::ImageRgb8(tall), 320);
        assert_eq!(tall.dimensions(), (320, 200));
        assert!(tall.pixels().all(|pixel| pixel.0 == [255; 4]));
    }

    #[test]
    fn cards_are_five_to_a_row_with_every_tab_there() {
        let grid = |count| Layout::new(CtrlTabLayout::Grid, LAPTOP, count, 1);
        for count in [5, 7, 12, 24, 40] {
            let layout = grid(count);
            assert_eq!((layout.line, &layout.shown), (5, &(0..count)), "{count} tabs");
        }
        assert_eq!(grid(3).line, 3, "no empty room in one row");
        // They keep their size, then get smaller, then flatter.
        assert_eq!(grid(12).picture, (160.0, 100.0));
        assert!(grid(24).picture.0 >= 128.0 && grid(24).picture.0 < 160.0, "{:?}", grid(24));
        let flat = grid(40).picture;
        assert!(flat.0 == 160.0 && flat.1 >= card::FLAT && flat.1 < 100.0, "{flat:?}");
    }

    #[test]
    fn rows_fill_one_column_before_a_second_starts() {
        let vertical = |count| Layout::new(CtrlTabLayout::Vertical, LAPTOP, count, 1);
        assert_eq!((vertical(7).line, vertical(7).cell), (7, (360.0, 54.0)));
        let full = vertical(17);
        assert!(full.line == 17 && full.cell.1 >= address_panel::ROW && full.cell.1 < 54.0, "{full:?}");
        assert_eq!((vertical(24).line, vertical(24).shown), (12, 0..24));
        assert_eq!((vertical(40).line, vertical(40).shown), (14, 0..40));
    }

    #[test]
    fn the_panel_always_fits_with_the_selection_in_it() {
        for kind in [CtrlTabLayout::Grid, CtrlTabLayout::Vertical] {
            for window in [(180.0, 160.0), (400.0, 300.0), (600.0, 400.0), (720.0, 900.0), LAPTOP, (2560.0, 1440.0)] {
                for count in [2, 3, 5, 12, 41, 100, 500] {
                    for selected in [0, count / 2, count - 1] {
                        let layout = Layout::new(kind, window, count, selected);
                        let (width, height) = panel(&layout);
                        let case = format!("{kind:?} {window:?} {selected} of {count}: {layout:?}");
                        assert!(layout.shown.contains(&selected) && layout.shown.end <= count, "{case}");
                        assert!(width <= window.0 && height <= window.1, "{width} by {height}, {case}");
                    }
                }
            }
        }
        // Even a hundred tabs are all there in a window of an ordinary size.
        for kind in [CtrlTabLayout::Grid, CtrlTabLayout::Vertical] {
            assert_eq!(Layout::new(kind, LAPTOP, 100, 0).shown, 0..100, "{kind:?}");
        }
    }

    #[test]
    fn cards_keep_still_while_the_selection_moves_among_them() {
        let shown = |selected| Layout::new(CtrlTabLayout::Grid, (600.0, 400.0), 500, selected).shown;
        let first = shown(0);
        assert_eq!(shown(first.end - 1), first);
        assert_eq!(shown(first.end).start, first.end);
        assert_eq!(shown(499).end, 500);
    }
}
