//! A tab's icon (`Favicon.tsx`): the page's own icon, sharp on Retina; a
//! symbol until it arrives. Icons that are all one dark or light colour
//! are drawn in the ink colour where they would vanish. A sleeping tab
//! shows an empty slot; WebKit tabs and muted or paused ones carry a
//! badge.

use crate::image_cache::{ImageCache, retire};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use gpui::{
    App, Global, ImageSource, IntoElement, ObjectFit, ParentElement, RenderImage, RenderOnce, Styled, StyledImage, Window, div,
    img,
};
use image::{Frame, RgbaImage, imageops};
use merlin_protocol::{Tab, TabEngine};
use merlin_state::favicon::{TONE_SIDE, data_url_bytes, fallback_symbol, icon_tone, is_template, sound_badge};
use merlin_state::store::IconTone;
use merlin_theme::tokens::{geometry, opacity};
use merlin_theme::{Mode, Rgba, Role};
use smallvec::SmallVec;

use crate::icon::{IconSize, IconWeight, icon};
use crate::style::{Radius, Space, Tokens, pt, theme};

const CACHE_LIMIT: usize = 600;

/// A data URL's hash, and the ink a template is drawn in.
type ImageKey = (u64, Option<[u8; 4]>);

#[derive(Default)]
struct Decoded {
    images: ImageCache<ImageKey, CACHE_LIMIT, { 16 * 1024 * 1024 }>,
}

impl Global for Decoded {}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    image::load_from_memory(bytes).ok().map(|image| image.to_rgba8())
}

/// What one colour the icon at `url` is, judged at 16 px. Slow enough to
/// run off the main thread.
pub fn image_tone(url: &str) -> Option<IconTone> {
    let image = decode(&data_url_bytes(url)?)?;
    let small = imageops::resize(&image, TONE_SIDE, TONE_SIDE, imageops::FilterType::Triangle);
    icon_tone(small.as_raw())
}

/// The icon at `url` ready to draw, in `ink` when it is a template.
fn render_image(url: &str, ink: Option<Rgba>, cx: &mut App) -> Option<Arc<RenderImage>> {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    let key = (hasher.finish(), ink.map(|c| [c.r, c.g, c.b, (c.a * 255.0) as u8]));
    let decoded = cx.default_global::<Decoded>();
    if let Some(image) = decoded.images.get(&key) {
        return image.clone();
    }
    let image = data_url_bytes(url).and_then(|bytes| decode(&bytes)).map(|mut pixels| {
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
    /// The icon's data URL, once Chromium has sent it.
    url: Option<String>,
    tone: Option<IconTone>,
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
    pub fn new(tab: Arc<Tab>, url: Option<String>, tone: Option<IconTone>) -> Self {
        Self { tab, url, tone, large: false, busy: false, badges: false, on_visible: None }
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
            let ink = is_template(self.tone, theme.mode == Mode::Dark).then(|| theme.colors.get(Role::IconPrimary));
            match self.url.as_deref().and_then(|url| render_image(url, ink, cx)) {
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
        let sound = (self.badges && !sleeping && !tab.pinned)
            .then(|| sound_badge(tab))
            .flatten()
            .map(|symbol| badge(Role::SoundBadge, symbol, Role::TextOnSoundBadge, window, cx).left(pt(-Space::Xs.value())));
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
    url: Option<String>,
    tone: Option<IconTone>,
    on_visible: Option<PageRequest>,
}

impl std::fmt::Debug for PageIcon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageIcon").field("tone", &self.tone).finish_non_exhaustive()
    }
}

impl PageIcon {
    pub fn new(url: Option<String>, tone: Option<IconTone>) -> Self {
        Self { url, tone, on_visible: None }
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
        let ink = is_template(self.tone, theme.mode == Mode::Dark).then(|| theme.colors.get(Role::IconPrimary));
        match self.url.as_deref().filter(|url| !url.is_empty()).and_then(|url| render_image(url, ink, cx)) {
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
        assert_eq!(image_tone(&url), Some(IconTone::Dark));
        assert_eq!(image_tone("data:image/png;base64,AAAA"), None);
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
