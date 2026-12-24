//! A tab's icon (`Favicon.tsx`): the page's own icon, sharp on Retina; a
//! symbol until it arrives. Icons that are all one dark or light colour
//! are drawn in the ink colour where they would vanish. A sleeping tab
//! shows an empty slot; WebKit tabs and muted or paused ones carry a
//! badge.

use crate::image_cache::{ImageCache, retire};
use std::sync::Arc;

use gpui::{
    App, Global, ImageSource, IntoElement, ObjectFit, ParentElement, RenderImage, RenderOnce, Styled, StyledImage, Window, div,
    img,
};
use image::{Frame, RgbaImage, imageops};
use merlin_protocol::{Tab, TabEngine};
use merlin_state::favicon::{CachedIcon, IconData, TONE_SIDE, fallback_symbol, icon_tone, is_template, sound_badge};
use merlin_state::store::IconTone;
use merlin_theme::motion::{GLYPH_FROM, curve, duration};
use merlin_theme::tokens::{geometry, opacity};
use merlin_theme::{Mode, Rgba, Role};
use smallvec::SmallVec;

use crate::icon::{IconSize, IconWeight, icon};
use crate::motion::use_shown;
use crate::style::{Radius, Space, Tokens, pt, theme};

const CACHE_LIMIT: usize = 600;

/// An image's hash, and the ink a template is drawn in.
type ImageKey = (u64, Option<[u8; 4]>);

#[derive(Default)]
struct Decoded {
    images: ImageCache<ImageKey, CACHE_LIMIT, { 16 * 1024 * 1024 }>,
}

impl Global for Decoded {}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes).ok().map(|image| image.into_rgba8())
}

fn image_tone(image: &RgbaImage) -> Option<IconTone> {
    if image.dimensions() == (TONE_SIDE, TONE_SIDE) {
        return icon_tone(image.as_raw());
    }
    let small = imageops::resize(image, TONE_SIDE, TONE_SIDE, imageops::FilterType::Triangle);
    icon_tone(small.as_raw())
}

/// Decode a visible tab's icon on a worker. The pixels used to identify
/// template icons become the first frame in the existing image cache.
pub struct PreparedIcon {
    icon: CachedIcon,
    pixels: Option<RgbaImage>,
}

impl std::fmt::Debug for PreparedIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedIcon")
            .field("dimensions", &self.pixels.as_ref().map(RgbaImage::dimensions))
            .field("tone", &self.icon.tone)
            .finish()
    }
}

impl PreparedIcon {
    pub fn from_url(url: &str) -> Self {
        let data = IconData::from_url(url).map(Arc::new);
        let pixels = data.as_deref().and_then(|d| decode(d.bytes()));
        let tone = pixels.as_ref().and_then(image_tone);
        Self { icon: CachedIcon { data, tone }, pixels }
    }

    pub fn install(self, cx: &mut App) -> CachedIcon {
        let Self { icon, pixels } = self;
        if let Some(data) = icon.data.as_deref() {
            let theme = theme(cx);
            let ink = is_template(icon.tone, theme.mode == Mode::Dark).then(|| theme.colors.get(Role::IconPrimary));
            let _ = cached_image(data, ink, cx, || pixels);
        }
        icon
    }
}

/// The icon ready to draw, in `ink` when it is a template.
fn render_image(data: &IconData, ink: Option<Rgba>, cx: &mut App) -> Option<Arc<RenderImage>> {
    cached_image(data, ink, cx, || decode(data.bytes()))
}

fn cached_image(
    data: &IconData,
    ink: Option<Rgba>,
    cx: &mut App,
    load: impl FnOnce() -> Option<RgbaImage>,
) -> Option<Arc<RenderImage>> {
    let key = (data.cache_key(), ink.map(|c| [c.r, c.g, c.b, (c.a * 255.0) as u8]));
    let decoded = cx.default_global::<Decoded>();
    if let Some(image) = decoded.images.get(&key) {
        return image.clone();
    }
    let image = load().map(|mut pixels| {
        for pixel in pixels.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            pixel.0 = match ink {
                Some(ink) => [ink.b, ink.g, ink.r, (f32::from(a) * ink.a) as u8],
                None => [b, g, r, a],
            };
        }
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(pixels), 1)))
    });
    let retired = decoded.images.insert(key, image.clone());
    retire(retired, cx);
    image
}

/// A tab's icon in its fixed square (16 pt, 20 pt large), so a title
/// never moves when the icon arrives.
#[derive(IntoElement)]
pub struct Favicon {
    tab: Arc<Tab>,
    icon: CachedIcon,
    large: bool,
    busy: bool,
    badges: bool,
    on_visible: Option<IconRequest>,
}

type IconRequest = Box<dyn Fn(&Window, &mut App)>;
type PageRequest = Box<dyn Fn(&mut App)>;

impl std::fmt::Debug for Favicon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Favicon").field("tab", &self.tab.id).finish_non_exhaustive()
    }
}

impl Favicon {
    pub fn new(tab: Arc<Tab>, cached: Option<&CachedIcon>) -> Self {
        Self { tab, icon: cached.cloned().unwrap_or_default(), large: false, busy: false, badges: false, on_visible: None }
    }

    pub fn on_visible(mut self, load: impl Fn(&Window, &mut App) + 'static) -> Self {
        self.on_visible = Some(Box::new(load));
        self
    }

    pub fn large(mut self, large: bool) -> Self {
        self.large = large;
        self
    }

    /// A background tab loading: the icon dims while it does.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The WebKit and sound badges, and the sleeping slot for unpinned tabs.
    pub fn badges(mut self, badges: bool) -> Self {
        self.badges = badges;
        self
    }
}

impl RenderOnce for Favicon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let tab = &self.tab;
        let side = pt(if self.large { geometry::ICON_LARGE } else { geometry::FAVICON });
        let symbol_size = if self.large { IconSize::Regular } else { IconSize::Small };
        let sleeping = self.badges && tab.discarded == Some(true) && !tab.pinned;
        let mut slot = div().size(side).flex().items_center().justify_center();
        if !sleeping
            && tab.symbol.is_none()
            && let Some(load) = self.on_visible
        {
            slot = slot.on_children_prepainted(move |children, window, cx| {
                let viewport = window.content_mask().bounds.dilate(side);
                if children.first().is_some_and(|bounds| viewport.intersects(bounds)) {
                    load(window, cx);
                }
            });
        }
        let face = if sleeping {
            slot.radius(Radius::Xs).fill(Role::IconDisabled, &theme).into_any_element()
        } else if let Some(symbol) = tab.symbol.clone() {
            slot.child(icon(symbol, Role::IconPrimary, symbol_size, IconWeight::Medium, &theme, window, cx)).into_any_element()
        } else {
            let ink = is_template(self.icon.tone, theme.mode == Mode::Dark).then(|| theme.colors.get(Role::IconPrimary));
            match self.icon.data.as_deref().and_then(|data| render_image(data, ink, cx)) {
                Some(image) => {
                    slot.child(img(ImageSource::Render(image)).size(side).object_fit(ObjectFit::Contain)).into_any_element()
                }
                None => {
                    let symbol = fallback_symbol(tab);
                    let tone = if tab.loading && symbol != "speaker.wave.2" { Role::TabLoading } else { Role::IconSecondary };
                    slot.child(icon(symbol, tone, symbol_size, IconWeight::Medium, &theme, window, cx)).into_any_element()
                }
            }
        };
        let badge = |role: Role, symbol: &'static str, tone: Role, window: &mut Window, cx: &mut App| {
            div()
                .absolute()
                .bottom(pt(-Space::Xs.value()))
                .size(pt(geometry::ENGINE_BADGE))
                .radius(Radius::Pill)
                .fill(role, &theme)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(symbol, tone, IconSize::Chevron, IconWeight::Medium, &theme, window, cx))
        };
        let engine = (self.badges && tab.engine == Some(TabEngine::Webkit))
            .then(|| badge(Role::EngineBadge, "safari", Role::IconSecondary, window, cx).right(pt(-Space::Xs.value())));
        // The sound badge grows in and shrinks out, so it is seen to come and go.
        let sound = self.badges.then(|| {
            let symbol = (!sleeping && !tab.pinned).then(|| sound_badge(tab)).flatten();
            let id = gpui::SharedString::from(format!("sound-badge-{}", tab.id));
            use_shown(id, symbol, (duration::BASE, duration::BASE), curve::GLIDE, theme.reduce_motion, window, cx)
        });
        let sound = sound.flatten().map(|(symbol, shown)| {
            badge(Role::SoundBadge, symbol, Role::TextOnSoundBadge, window, cx)
                .left(pt(-Space::Xs.value()))
                .opacity(shown as f32)
                .scale((GLYPH_FROM + (1.0 - GLYPH_FROM) * shown) as f32)
        });
        let dim = if sleeping {
            opacity::SLEEPING
        } else if self.busy {
            opacity::DIM
        } else {
            1.0
        };
        div().relative().flex_none().opacity(dim).child(face).children(engine).children(sound)
    }
}

/// A page's icon from the history, for a bookmark or a history row
/// (`PageFavicon`): the globe until one comes, or when there is none.
#[derive(IntoElement)]
pub struct PageIcon {
    icon: CachedIcon,
    on_visible: Option<PageRequest>,
}

impl std::fmt::Debug for PageIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageIcon").field("tone", &self.icon.tone).finish_non_exhaustive()
    }
}

impl PageIcon {
    pub fn new(cached: Option<&CachedIcon>) -> Self {
        Self { icon: cached.cloned().unwrap_or_default(), on_visible: None }
    }

    /// The slot always has the same size, so its child's actual bounds
    /// let the owner skip lookups behind a scroll container's clip.
    pub fn on_visible(mut self, load: impl Fn(&mut App) + 'static) -> Self {
        self.on_visible = Some(Box::new(load));
        self
    }
}

impl RenderOnce for PageIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = theme(cx);
        let side = pt(geometry::FAVICON);
        let mut slot = div().size(side).flex_none().flex().items_center().justify_center();
        if let Some(load) = self.on_visible {
            slot = slot.on_children_prepainted(move |children, window, cx| {
                let viewport = window.content_mask().bounds.dilate(side);
                if children.first().is_some_and(|bounds| viewport.intersects(bounds)) {
                    load(cx);
                }
            });
        }
        let ink = is_template(self.icon.tone, theme.mode == Mode::Dark).then(|| theme.colors.get(Role::IconPrimary));
        match self.icon.data.as_deref().and_then(|data| render_image(data, ink, cx)) {
            Some(image) => slot.child(img(ImageSource::Render(image)).size(side).object_fit(ObjectFit::Contain)),
            None => slot.child(icon("globe", Role::IconSecondary, IconSize::Small, IconWeight::Medium, &theme, window, cx)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_png_icon_has_a_tone() {
        let mut png = Vec::new();
        let black = RgbaImage::from_pixel(32, 32, image::Rgba([0, 0, 0, 255]));
        black.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).expect("encode");
        let url = format!("data:image/png;base64,{}", encode(&png));
        let loaded = PreparedIcon::from_url(&url);
        assert_eq!(loaded.icon.tone, Some(IconTone::Dark));
        assert_eq!(loaded.icon.data.unwrap().bytes(), png);
        assert_eq!(loaded.pixels.unwrap(), black);
        let invalid = PreparedIcon::from_url("data:image/png;base64,AAAA");
        assert!(invalid.icon.data.is_some());
        assert!(invalid.icon.tone.is_none());
        assert!(invalid.pixels.is_none());
    }

    #[test]
    fn native_size_tone_uses_the_same_rgba_as_the_resizer() {
        let image = RgbaImage::from_fn(TONE_SIDE, TONE_SIDE, |x, _| {
            if x < 3 { image::Rgba([250, 0, 0, 0]) } else { image::Rgba([0, 0, 0, 255]) }
        });
        let previous = imageops::resize(&image, TONE_SIDE, TONE_SIDE, imageops::FilterType::Triangle);
        assert_eq!(image_tone(&image), icon_tone(previous.as_raw()));
        assert_eq!(image_tone(&image), Some(IconTone::Dark));
    }

    #[gpui::test]
    fn prepared_pixels_are_reused_for_the_first_draw_in_both_themes(cx: &mut gpui::TestAppContext) {
        use merlin_protocol::Appearance;
        use merlin_protocol::vocabulary::{AppearanceAccent, AppearanceMode};
        use merlin_theme::{Theme, chrome::classic_look};

        cx.update(|cx| {
            for mode in [AppearanceMode::Light, AppearanceMode::Dark] {
                let appearance = Appearance { mode, accent: AppearanceAccent::Ocean, reduce_motion: false };
                crate::style::set_theme(Theme::resolve(&appearance, false, false, classic_look()), cx);
                for (pixel, template) in [
                    ([12, 72, 254, 192], false),
                    ([0, 0, 0, 192], mode == AppearanceMode::Dark),
                    ([255, 255, 255, 192], mode == AppearanceMode::Light),
                ] {
                    let mut png = Vec::new();
                    RgbaImage::from_pixel(32, 32, image::Rgba(pixel))
                        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                        .expect("encode");
                    let url = format!("data:image/png;base64,{}", encode(&png));
                    let prepared = std::thread::spawn(move || PreparedIcon::from_url(&url)).join().unwrap();
                    let installed = prepared.install(cx);
                    let data = installed.data.as_deref().unwrap();
                    let ink = template.then(|| theme(cx).colors.get(Role::IconPrimary));
                    let frame = cached_image(data, ink, cx, || panic!("decoded twice")).unwrap();
                    let [r, g, b, a] = pixel;
                    let expected = ink.map_or([b, g, r, a], |c| [c.b, c.g, c.r, (f32::from(a) * c.a) as u8]);
                    assert_eq!(frame.as_bytes(0).unwrap(), expected.repeat(32 * 32));
                    let again = render_image(data, ink, cx).unwrap();
                    assert!(Arc::ptr_eq(&frame, &again));
                }
            }
        });
    }

    fn encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
            for i in 0..=chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        while !out.len().is_multiple_of(4) {
            out.push('=');
        }
        out
    }
}
