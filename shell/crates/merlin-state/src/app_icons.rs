//! Merlin's app icons (`AppIcons.swift`): the painted falcon in eight
//! colourways. The choice is a shell preference; the Dock shows it while
//! Merlin runs and, through the Dock tile plug-in, after it quits.
//!
//! Adapted in part from Ardia's AppIcons.
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

/// The shell preference holding the choice, without `MerlinShell.`.
pub const KEY: &str = "appIcon";

/// Each icon's id and name, in Settings' order. "default" is the bundle's.
pub const VARIANTS: [(&str, &str); 8] = [
    ("default", "Ice Blue"),
    ("sea-glass", "Sea Glass"),
    ("lapis", "Lapis"),
    ("graphite", "Graphite"),
    ("poppy", "Poppy"),
    ("mulberry", "Mulberry"),
    ("orchid", "Orchid"),
    ("citron", "Citron"),
];

/// A saved choice, or the default for one that is missing or unknown.
pub fn validated(id: Option<&str>) -> &'static str {
    id.and_then(|id| VARIANTS.iter().find(|(v, _)| *v == id)).map_or("default", |(v, _)| v)
}

/// The bundled picture's name, without `.png`.
pub fn file_name(id: &str) -> String {
    format!("MerlinAppIcon-{id}")
}

/// macOS 26's Tinted and Clear icon styles restyle only the bundle's own
/// icon, so every choice steps aside for them.
pub fn restyles_icons(theme: Option<&str>) -> bool {
    theme.is_some_and(|t| t.starts_with("Tinted") || t.starts_with("Clear"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_choices_fall_back_to_the_default() {
        assert_eq!(validated(Some("lapis")), "lapis");
        assert_eq!(validated(Some("aurora")), "default");
        assert_eq!(validated(None), "default");
        assert_eq!(file_name("sea-glass"), "MerlinAppIcon-sea-glass");
    }

    #[test]
    fn tinted_and_clear_styles_keep_the_bundle_icon() {
        assert!(restyles_icons(Some("TintedDark")));
        assert!(restyles_icons(Some("ClearLight")));
        assert!(!restyles_icons(Some("Dark")));
        assert!(!restyles_icons(None));
    }
}
