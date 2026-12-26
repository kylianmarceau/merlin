//! Bundled pictures drawn in a colour: template masks (the start page's
//! falcon, the Go button's prompt) whose alpha is the shape, tinted as
//! React Native's `tintColor` tints them, or drawn as they are.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{App, Global, ImageSource, IntoElement, ObjectFit, RenderImage, Styled, StyledImage, Window, img};
use image::Frame;
use merlin_theme::Rgba;
use merlin_theme::space_tint::SpaceTint;
use smallvec::SmallVec;

type Key = (&'static str, Option<[u8; 4]>);

/// A picture painted in a Space's hue.
struct InSpace {
    tint: [i16; 2],
    image: Option<Arc<RenderImage>>,
    used: u64,
}

#[derive(Default)]
struct Pictures {
    images: HashMap<Key, Option<Arc<RenderImage>>>,
    in_spaces: HashMap<&'static str, Vec<InSpace>>,
    uses: u64,
}

impl Global for Pictures {}

/// Decoded pictures at least this large (a 128-pixel square: the start
/// page's falcons and grain) keep one copy,
/// in the window's atlas, once drawn. Smaller ones, drawn in every window,
/// stay decoded.
const LARGE_PICTURE_BYTES: usize = 64 * 1024;

/// The picture `bytes` (a PNG or JPEG), named `name`, in `ink` when given:
/// every pixel takes the ink's colour and keeps its own alpha.
///
/// A large picture is handed out decoded the first time only: the cache
/// keeps a stand-in with the same ID and size but no pixels, so once the
/// window has drawn it into its atlas the picture is not held twice. A
/// window that has not drawn it decodes it again.
pub fn picture(name: &'static str, bytes: &'static [u8], ink: Option<Rgba>, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = (name, ink.map(|c| [c.r, c.g, c.b, (c.a * 255.0) as u8]));
    let pictures = cx.default_global::<Pictures>();
    if let Some(image) = pictures.images.get(&key) {
        return image.clone();
    }
    let (image, kept) = keep(move || decode(bytes, ink));
    // A handful of pictures in a few colours each: kept as long as the app runs.
    pictures.images.insert(key, kept);
    image
}

/// A picture as it is handed out the first time, and as the cache keeps it.
fn keep(
    decode: impl Fn() -> Option<RenderImage> + Send + Sync + 'static,
) -> (Option<Arc<RenderImage>>, Option<Arc<RenderImage>>) {
    let image = decode().map(Arc::new);
    let kept = image.as_ref().map(|image| match image.as_bytes(0) {
        Some(pixels) if pixels.len() >= LARGE_PICTURE_BYTES => Arc::new(image.without_pixels(decode)),
        _ => image.clone(),
    });
    (image, kept)
}

/// The Spaces' hues one picture is kept in at once: two windows', each on
/// its way from another.
const SPACES_KEPT: usize = 4;

/// The picture `bytes`, named `name`, in a Space's hue: every pixel keeps its
/// brightness and its alpha. The hue it has gone longest without is let go.
pub fn picture_in_space(
    name: &'static str,
    bytes: &'static [u8],
    tint: SpaceTint,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let key = tint.key();
    let pictures = cx.default_global::<Pictures>();
    pictures.uses += 1;
    let used = pictures.uses;
    let held = pictures.in_spaces.entry(name).or_default();
    if let Some(picture) = held.iter_mut().find(|picture| picture.tint == key) {
        picture.used = used;
        return picture.image.clone();
    }
    if held.len() >= SPACES_KEPT
        && let Some(oldest) = (0..held.len()).min_by_key(|&n| held[n].used)
        && let Some(image) = held.swap_remove(oldest).image
    {
        window.drop_image(image).ok();
    }
    let (image, kept) = keep(move || decode_in_space(bytes, tint.stepped()));
    held.push(InSpace { tint: key, image: kept, used });
    image
}

fn decode_in_space(bytes: &[u8], tint: SpaceTint) -> Option<RenderImage> {
    image::load_from_memory(bytes).ok().map(|decoded| {
        let mut pixels = decoded.to_rgba8();
        // Shaded art repeats its colours: each is worked out once.
        let mut worn = HashMap::<[u8; 3], [u8; 3]>::new();
        for pixel in pixels.pixels_mut().filter(|pixel| pixel.0[3] > 0) {
            let [r, g, b, a] = pixel.0;
            let [r, g, b] = *worn.entry([r, g, b]).or_insert_with_key(|&drawn| tint.wear_pixel(drawn));
            // GPUI draws BGRA.
            pixel.0 = [b, g, r, a];
        }
        RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1))
    })
}

fn decode(bytes: &[u8], ink: Option<Rgba>) -> Option<RenderImage> {
    image::load_from_memory(bytes).ok().map(|decoded| {
        let mut pixels = decoded.to_rgba8();
        for pixel in pixels.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            // GPUI draws BGRA.
            pixel.0 = match ink {
                Some(ink) => [ink.b, ink.g, ink.r, (f32::from(a) * ink.a) as u8],
                None => [b, g, r, a],
            };
        }
        RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1))
    })
}

/// Lets go of the picture `name` in every colour, here and in the window's
/// atlas, for a large picture no longer shown: drawing it again decodes it
/// again.
pub fn forget(name: &'static str, window: &mut Window, cx: &mut App) {
    let Some(pictures) = cx.try_global::<Pictures>() else { return };
    if !pictures.images.keys().any(|(n, _)| *n == name) {
        return;
    }
    let pictures = cx.global_mut::<Pictures>();
    let kept: Vec<_> = pictures.images.keys().filter(|(n, _)| *n == name).copied().collect();
    for key in kept {
        if let Some(Some(image)) = pictures.images.remove(&key) {
            window.drop_image(image).ok();
        }
    }
}

/// Whether the picture `name` is held, in any colour.
pub fn holds(name: &'static str, cx: &App) -> bool {
    cx.try_global::<Pictures>().is_some_and(|p| p.images.keys().any(|(n, _)| *n == name))
}

/// A drawn bitmap (BGRA, straight alpha, as the platform draws them) as
/// an image GPUI can show.
pub fn bitmap(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let pixels = image::RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1))))
}

/// The picture as an element, fitted into its box.
pub fn picture_element(image: Arc<RenderImage>) -> impl IntoElement + Styled {
    img(ImageSource::Render(image)).object_fit(ObjectFit::Contain)
}
