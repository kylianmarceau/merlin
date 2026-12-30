//! Restyling a site: the colours, fonts and sizes the panel offers, and what
//! it says about them. Chromium keeps the look and draws it.

use merlin_protocol::types::{HiddenBlock, SiteLook};

/// A colour to lay over a page, by name.
pub const COLOURS: [(&str, &str); 5] =
    [("Paper", "#F3DFB9"), ("Clay", "#EAB79C"), ("Rose", "#EDB3C0"), ("Moss", "#C3D3A0"), ("Sea", "#A5D2D6")];

/// How much of a colour the slider gives, in percent.
const AMOUNT: (u32, u32) = (15, 100);
/// The sizes of text, in percent, and how far one press goes.
pub const SIZES: (u32, u32) = (80, 150);
const SIZE_STEP: u32 = 10;

/// A font to choose: its key, its name, and the family that shows it here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    pub key: &'static str,
    pub name: &'static str,
    pub family: &'static str,
}

/// The fonts with a tile of their own, after the site's own.
pub const FONTS: [Font; 4] = [
    Font { key: "system", name: "System", family: ".AppleSystemUIFont" },
    Font { key: "rounded", name: "Rounded", family: ".AppleSystemUIFontRounded" },
    Font { key: "Charter", name: "Charter", family: "Charter" },
    Font { key: "mono", name: "Mono", family: ".AppleSystemUIFontMonospaced" },
];

/// A swatch: what it is called and its colour, which is empty for the
/// site's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swatch {
    pub name: &'static str,
    pub colour: String,
}

/// The swatches: none, the five, the Space's own, and what the site wears
/// when that is none of them.
pub fn swatches(space: Option<String>, worn: &str) -> Vec<Swatch> {
    let mut swatches = vec![Swatch { name: "The site’s own", colour: String::new() }];
    swatches.extend(COLOURS.map(|(name, colour)| Swatch { name, colour: colour.to_owned() }));
    if let Some(space) = space {
        swatches.push(Swatch { name: "This Space’s colour", colour: space });
    }
    if !swatches.iter().any(|swatch| swatch.colour.eq_ignore_ascii_case(worn)) {
        swatches.push(Swatch { name: "Its colour now", colour: worn.to_owned() });
    }
    swatches
}

/// Where the slider is for an amount, from 0 to 1, and back.
pub fn amount_place(amount: u32) -> f64 {
    f64::from(amount.clamp(AMOUNT.0, AMOUNT.1) - AMOUNT.0) / f64::from(AMOUNT.1 - AMOUNT.0)
}
pub fn amount_at(place: f64) -> u32 {
    AMOUNT.0 + (place.clamp(0.0, 1.0) * f64::from(AMOUNT.1 - AMOUNT.0)).round() as u32
}

/// The next size up or down, or the same at either end.
pub fn stepped_size(size: u32, up: bool) -> u32 {
    let next = if up { size + SIZE_STEP } else { size.saturating_sub(SIZE_STEP) };
    next.clamp(SIZES.0, SIZES.1)
}

/// The font's name when it has no tile of its own.
pub fn other_font(look: &SiteLook) -> Option<&str> {
    (!look.font.is_empty() && !FONTS.iter().any(|font| font.key == look.font)).then_some(look.font.as_str())
}

/// Whether anything of the person's shows on the site.
pub fn styled(look: &SiteLook, hidden: u32) -> bool {
    !look.off && (hidden > 0 || *look != SiteLook::default())
}

/// The look after a change to it, which always shows.
pub fn changed(look: &SiteLook, change: impl FnOnce(&mut SiteLook)) -> SiteLook {
    let mut look = look.clone();
    change(&mut look);
    look.off = false;
    look
}

/// What the "Hide parts" tile says.
pub fn hidden_said(blocks: &[&HiddenBlock]) -> String {
    match blocks {
        [] => "Point at something to hide it".to_owned(),
        [one] if !one.label.is_empty() => format!("1 hidden: {}", one.label),
        more => format!("{} hidden", more.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(label: &str) -> HiddenBlock {
        HiddenBlock { site: "news.example".into(), selector: ".ad".into(), label: label.into() }
    }

    #[test]
    fn the_colour_worn_always_has_a_swatch() {
        let space = "#87B7D8".to_owned();
        assert_eq!(swatches(None, "").len(), 6);
        assert_eq!(swatches(Some(space.clone()), "").len(), 7);
        // One of them, however it is written.
        assert_eq!(swatches(Some(space.clone()), "#f3dfb9").len(), 7);
        // Another Space's: it keeps a place of its own.
        let odd = swatches(Some(space), "#123456");
        assert_eq!(odd.last().map(|swatch| swatch.colour.as_str()), Some("#123456"));
        assert_eq!(odd.len(), 8);
        // Every one of them is a colour Chromium takes.
        for swatch in &odd[1..] {
            let digits = swatch.colour.strip_prefix('#').unwrap_or_default();
            assert!(digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()), "{swatch:?}");
        }
    }

    #[test]
    fn the_slider_and_the_sizes_stay_in_range() {
        for amount in 15..=100 {
            assert_eq!(amount_at(amount_place(amount)), amount);
        }
        assert_eq!((amount_at(-1.0), amount_at(2.0)), (15, 100));
        assert_eq!(amount_place(0), 0.0);
        assert_eq!((stepped_size(100, true), stepped_size(100, false)), (110, 90));
        assert_eq!((stepped_size(150, true), stepped_size(80, false)), (150, 80));
    }

    #[test]
    fn a_change_shows_even_on_a_site_whose_look_was_off() {
        let off = SiteLook { off: true, dark: true, ..SiteLook::default() };
        assert!(!styled(&off, 3));
        let look = changed(&off, |look| look.size = 120);
        assert_eq!(look, SiteLook { dark: true, size: 120, ..SiteLook::default() });
        assert!(styled(&look, 0));
        assert!(styled(&SiteLook::default(), 1));
        assert!(!styled(&SiteLook::default(), 0));
    }

    #[test]
    fn a_font_without_a_tile_is_named() {
        let with = |font: &str| SiteLook { font: font.into(), ..SiteLook::default() };
        assert_eq!(other_font(&with("")), None);
        assert_eq!(other_font(&with("rounded")), None);
        assert_eq!(other_font(&with("Avenir Next")), Some("Avenir Next"));
    }

    #[test]
    fn hidden_parts_are_counted_in_words() {
        let (one, two) = (block("Newsletter"), block(""));
        assert_eq!(hidden_said(&[]), "Point at something to hide it");
        assert_eq!(hidden_said(&[&one]), "1 hidden: Newsletter");
        assert_eq!(hidden_said(&[&two]), "1 hidden");
        assert_eq!(hidden_said(&[&one, &two]), "2 hidden");
    }

    #[test]
    fn only_what_differs_from_the_sites_own_is_sent() {
        assert_eq!(serde_json::to_value(SiteLook::default()).unwrap(), serde_json::json!({}));
        let look = SiteLook { dark: true, font: "mono".into(), ..SiteLook::default() };
        assert_eq!(serde_json::to_value(&look).unwrap(), serde_json::json!({"dark": true, "font": "mono"}));
        let read: SiteLook = serde_json::from_value(serde_json::json!({"colour": "#A5D2D6", "amount": 40})).unwrap();
        assert_eq!(read, SiteLook { colour: "#A5D2D6".into(), amount: 40, ..SiteLook::default() });
    }
}
