//! Page icons (`Favicon.tsx`, `IconTone` in `ShellMenus.swift`): Chromium
//! sends them as data URLs. An icon that is all one dark colour (GitHub's
//! black mark) is drawn in the ink colour on the dark shell, and an
//! all-white one on the light shell, so neither vanishes.

use std::hash::BuildHasher;
use std::sync::{Arc, LazyLock};

use base64::engine::general_purpose::{GeneralPurpose, PAD_INDIFFERENT};
use base64::{Engine as _, alphabet};
use merlin_protocol::Tab;

use crate::format::is_start_url;
use crate::store::IconTone;

/// The side the tone is judged at, in pixels.
pub const TONE_SIDE: u32 = 16;

/// The encoded image, shared by the window, the tone worker and any
/// number of drawn rows. Hash once when the data URL arrives.
#[derive(Debug, PartialEq, Eq)]
pub struct IconData {
    key: u64,
    bytes: Vec<u8>,
}

impl IconData {
    pub fn from_url(url: &str) -> Option<Self> {
        // The decoded image cache is shared across windows. Use the same
        // per-process seed for all producers, including background workers.
        static HASHER: LazyLock<foldhash::fast::RandomState> = LazyLock::new(Default::default);
        let bytes = data_url_bytes(url).filter(|bytes| !bytes.is_empty())?;
        Some(Self { key: HASHER.hash_one(&bytes), bytes })
    }

    pub fn cache_key(&self) -> u64 {
        self.key
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// An entry with no data records a lookup that returned no icon.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CachedIcon {
    pub data: Option<Arc<IconData>>,
    pub tone: Option<IconTone>,
}

/// A `data:` URL's bytes, if it is base64 encoded.
pub fn data_url_bytes(url: &str) -> Option<Vec<u8>> {
    let rest = url.strip_prefix("data:")?;
    let (header, body) = rest.split_once(',')?;
    if !header.ends_with(";base64") {
        return None;
    }
    // Chromium's PNGs and JPEGs decode straight into the result buffer.
    // Only nonstandard forms need a temporary copy for normalization.
    const DECODER: GeneralPurpose =
        GeneralPurpose::new(&alphabet::STANDARD, PAD_INDIFFERENT.with_decode_allow_trailing_bits(true));
    if let Ok(bytes) = DECODER.decode(body) {
        return Some(bytes);
    }
    let digits: Vec<u8> = body
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
        .map(|c| match c {
            b'-' => b'+',
            b'_' => b'/',
            _ => c,
        })
        .collect();
    DECODER.decode(digits).ok()
}

/// What one colour an icon is, from its pixels as straight (not
/// premultiplied) RGBA. Mostly-transparent pixels don't count.
pub fn icon_tone(rgba: &[u8]) -> Option<IconTone> {
    let (mut count, mut dark, mut light, mut coloured) = (0u32, 0u32, 0u32, 0u32);
    for [r, g, b, a] in rgba.as_chunks::<4>().0 {
        if f64::from(*a) / 255.0 <= 0.5 {
            continue;
        }
        let [r, g, b] = [*r, *g, *b].map(|c| f64::from(c) / 255.0);
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let chroma = r.max(g).max(b) - r.min(g).min(b);
        count += 1;
        if chroma > 0.2 {
            coloured += 1;
        } else if luma < 0.25 {
            dark += 1;
        } else if luma > 0.85 {
            light += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let share = |n: u32| f64::from(n) / f64::from(count);
    Some(if share(coloured) > 0.1 {
        IconTone::Colour
    } else if share(dark) > 0.8 {
        IconTone::Dark
    } else if share(light) > 0.8 {
        IconTone::Light
    } else {
        IconTone::Mixed
    })
}

/// Whether the icon would vanish on the shell, so is drawn in its ink.
pub fn is_template(tone: Option<IconTone>, dark: bool) -> bool {
    matches!((tone, dark), (Some(IconTone::Dark), true) | (Some(IconTone::Light), false))
}

/// The symbol shown until a tab's icon arrives, or when it has none.
pub fn fallback_symbol(tab: &Tab) -> &'static str {
    if !tab.pinned && tab.audible {
        "speaker.wave.2"
    } else if is_start_url(Some(&tab.url)) {
        "magnifyingglass"
    } else {
        "globe"
    }
}

/// The small badge on an unpinned tab's icon: muted, or its media paused.
pub fn sound_badge(tab: &Tab) -> Option<&'static str> {
    if tab.muted == Some(true) {
        Some("speaker.slash.fill")
    } else if tab.media.as_ref().is_some_and(|media| !media.playing) {
        Some("pause.fill")
    } else {
        None
    }
}

/// Whether the icon key is one Chromium can answer for. WebKit's icons
/// come with its pages.
pub fn loads_from_chromium(key: &str) -> bool {
    !key.is_empty() && !key.starts_with("webkit:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_urls_decode() {
        assert_eq!(data_url_bytes("data:image/png;base64,aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(data_url_bytes("data:image/png;base64,aGk"), Some(b"hi".to_vec()));
        assert_eq!(data_url_bytes("data:image/jpeg;base64,\n -/\t_+ "), Some(vec![251, 255, 254]));
        assert_eq!(data_url_bytes("data:image/png;base64,YQ==="), Some(b"a".to_vec()));
        assert_eq!(data_url_bytes("data:image/png;base64,YR"), Some(b"a".to_vec()));
        assert_eq!(data_url_bytes("data:image/png;base64,QQQQB"), None);
        assert_eq!(data_url_bytes("data:text/plain,hello"), None);
        assert_eq!(data_url_bytes("https://a.test/x.png"), None);
        assert_eq!(data_url_bytes("data:image/png;base64,a$=="), None);
    }

    #[test]
    fn image_keys_follow_the_bytes_in_any_supported_spelling() {
        let icon = IconData::from_url("data:image/png;base64,aGk=").unwrap();
        let other = std::thread::spawn(|| IconData::from_url("data:image/png;base64,aGk").unwrap()).join().unwrap();
        assert_eq!(icon.cache_key(), other.cache_key());
        assert_eq!(icon.bytes(), b"hi");
        assert_eq!(IconData::from_url("data:image/png;base64,"), None);
        assert_eq!(IconData::from_url("data:image/png;base64,?"), None);
    }

    fn pixels(colour: [u8; 4], n: usize) -> Vec<u8> {
        colour.repeat(n)
    }

    #[test]
    fn tones_follow_the_opaque_pixels() {
        assert_eq!(icon_tone(&pixels([10, 10, 10, 255], 16)), Some(IconTone::Dark));
        assert_eq!(icon_tone(&pixels([250, 250, 250, 255], 16)), Some(IconTone::Light));
        assert_eq!(icon_tone(&pixels([200, 30, 30, 255], 16)), Some(IconTone::Colour));
        assert_eq!(icon_tone(&pixels([128, 128, 128, 255], 16)), Some(IconTone::Mixed));
        assert_eq!(icon_tone(&pixels([0, 0, 0, 0], 16)), None);
        let mut mostly_dark = pixels([10, 10, 10, 255], 9);
        mostly_dark.extend(pixels([250, 30, 30, 255], 1));
        assert_eq!(icon_tone(&mostly_dark), Some(IconTone::Dark));
    }

    #[test]
    fn a_dark_icon_is_a_template_on_the_dark_shell() {
        assert!(is_template(Some(IconTone::Dark), true));
        assert!(!is_template(Some(IconTone::Dark), false));
        assert!(is_template(Some(IconTone::Light), false));
        assert!(!is_template(Some(IconTone::Colour), true));
    }

    #[test]
    fn webkit_icons_are_not_asked_of_chromium() {
        assert!(loads_from_chromium("12"));
        assert!(!loads_from_chromium("webkit:abc:1"));
        assert!(!loads_from_chromium(""));
    }
}
