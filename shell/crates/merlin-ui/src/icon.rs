//! SF Symbols (`Icon.tsx`): drawn by the platform into bitmaps, cached by
//! name, size, weight, colour and scale, and shown as images.

use crate::image_cache::{ImageCache, retire};
use std::sync::Arc;

use gpui::{App, Global, ImageSource, ObjectFit, RenderImage, SharedString, Window, img, prelude::*};
use image::{Frame, RgbaImage};
use merlin_theme::tokens::geometry;
use merlin_theme::{Rgba, Role, Theme};
use smallvec::SmallVec;

use crate::style::{color, pt};

/// A symbol's stroke weight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconWeight {
    Regular,
    #[default]
    Medium,
    Semibold,
    Bold,
}

/// An icon's size (`Icon.tsx`'s `sizes`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconSize {
    Chevron,
    Tiny,
    Small,
    Medium,
    #[default]
    Regular,
    Large,
}

impl IconSize {
    pub const fn points(self) -> f32 {
        match self {
            Self::Chevron => geometry::CHEVRON,
            Self::Tiny => geometry::ROUND_GLYPH,
            Self::Small => geometry::ICON_SMALL,
            Self::Medium => geometry::ICON_MEDIUM,
            Self::Regular => geometry::ICON,
            Self::Large => geometry::ICON_LARGE,
        }
    }
}

/// What to draw: a symbol at a size, weight, colour and scale.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolRequest<'a> {
    pub name: &'a str,
    pub points: f32,
    pub weight: IconWeight,
    pub color: Rgba,
    /// Pixels per point.
    pub scale: f32,
}

/// A drawn symbol: BGRA pixels with straight alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolPixels {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Draws symbols; the platform supplies it (`merlin-macos` on macOS).
pub type DrawSymbol = fn(&SymbolRequest<'_>) -> Option<SymbolPixels>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    points: u32,
    weight: IconWeight,
    color: [u8; 3],
    alpha: u32,
    scale: u32,
}

/// The drawn symbols, at most [`CACHE_LIMIT`] of them.
#[derive(Default)]
struct Symbols {
    draw: Option<DrawSymbol>,
    cache: ImageCache<(SharedString, Key), CACHE_LIMIT, { 8 * 1024 * 1024 }>,
}

impl Global for Symbols {}

/// Maximum number of decoded symbol variants.
pub const CACHE_LIMIT: usize = 512;

/// Lets icons draw with `draw`.
pub fn install_symbols(draw: DrawSymbol, cx: &mut App) {
    cx.set_global(Symbols { draw: Some(draw), cache: ImageCache::default() });
}

fn symbol_image(name: &SharedString, request: &SymbolRequest<'_>, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = Key {
        points: request.points.to_bits(),
        weight: request.weight,
        color: [request.color.r, request.color.g, request.color.b],
        alpha: request.color.a.to_bits(),
        scale: request.scale.to_bits(),
    };
    let symbols = cx.default_global::<Symbols>();
    if let Some(image) = symbols.cache.get(&(name.clone(), key)) {
        return image.clone();
    }
    let image = symbols.draw.and_then(|draw| draw(request)).and_then(|pixels| {
        let buffer = RgbaImage::from_raw(pixels.width, pixels.height, pixels.bgra)?;
        Some(Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(buffer), 1))))
    });
    let retired = symbols.cache.insert((name.clone(), key), image.clone());
    retire(retired, cx);
    image
}

/// A symbol's shape alone, to paint through in any colour: one picture for
/// every colour it is ever drawn in, so a colour on its way somewhere
/// doesn't fill the cache.
pub(crate) fn symbol_mask(
    name: &SharedString,
    points: f32,
    weight: IconWeight,
    window: &Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let shape = Rgba::BLACK;
    symbol_image(name, &SymbolRequest { name, points, weight, color: shape, scale: window.scale_factor() }, cx)
}

/// An SF Symbol tinted with a colour role, in a square of its size.
pub fn icon(
    name: impl Into<SharedString>,
    tone: Role,
    size: IconSize,
    weight: IconWeight,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    icon_ink(name, theme.colors.get(tone), size.points(), weight, window, cx)
}

/// An SF Symbol with a design-specific colour and point size.
pub fn icon_ink(
    name: impl Into<SharedString>,
    ink: Rgba,
    points: f32,
    weight: IconWeight,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let name: SharedString = name.into();
    let side = pt(points);
    let image = symbol_image(&name, &SymbolRequest { name: &name, points, weight, color: ink, scale: window.scale_factor() }, cx);
    let frame = gpui::div().flex_none().size(side).flex().items_center().justify_center();
    match image {
        Some(image) => frame.child(img(ImageSource::Render(image)).size(side).object_fit(ObjectFit::Contain)),
        None => frame,
    }
}

/// [`icon`] turned clockwise by `turns` about its centre. An image stays
/// upright however its parent turns, so this paints the symbol's shape as a
/// mask in the same colour.
#[allow(clippy::too_many_arguments, reason = "an icon's look, and how far it has turned")]
pub fn turned_icon(
    name: impl Into<SharedString>,
    tone: Role,
    size: IconSize,
    weight: IconWeight,
    turns: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let name: SharedString = name.into();
    let (points, ink) = (size.points(), theme.colors.get(tone));
    let image = symbol_mask(&name, points, weight, window, cx);
    let side = pt(points);
    gpui::div().flex_none().size(side).rotate(gpui::percentage(turns.rem_euclid(1.0))).children(image.map(|image| {
        gpui::canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                // As the upright icon is drawn: contained in its square.
                let pixels = image.size(0).map(|side| side.0 as f32);
                let fit = f32::from(bounds.size.width) / pixels.width.max(pixels.height).max(1.0);
                let size = pixels.map(|side| gpui::px(side * fit));
                let place = gpui::Bounds::centered_at(bounds.center(), size);
                let _ = window.paint_image_mask(place, image, 0, gpui::TransformationMatrix::unit(), color(ink));
            },
        )
        .size_full()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_come_from_the_tokens() {
        assert_eq!(IconSize::Regular.points(), 16.0);
        assert_eq!(IconSize::Small.points(), 13.0);
        assert_eq!(IconSize::Tiny.points(), 9.0);
    }
}
