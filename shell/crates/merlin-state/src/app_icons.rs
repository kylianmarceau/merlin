//! Merlin's app icons (`AppIcons.swift`): the painted tulip in seventeen
//! colourways. The choice is a shell preference; the Dock shows it while
//! Merlin runs and, through the Dock tile plug-in, after it quits.
//!
//! Adapted in part from Ardia's AppIcons.
//! Copyright 2026 Mantra Patel. Licensed under Apache-2.0 (see NOTICE).

/// The shell preference holding the choice, without `MerlinShell.`.
pub const KEY: &str = "appIcon";

/// Each icon's id and name, in Settings' order. "default" is the bundle's.
pub const VARIANTS: [(&str, &str); 17] = [
    ("default", "Paper"),
    ("ink", "Ink"),
    ("butter", "Butter"),
    ("poppy", "Poppy"),
    ("blush", "Blush"),
    ("raspberry", "Raspberry"),
    ("sunshine", "Sunshine"),
    ("tangerine", "Tangerine"),
    ("parade", "Parade"),
    ("mint", "Mint"),
    ("cobalt", "Cobalt"),
    ("lilac", "Lilac"),
    ("crocus", "Crocus"),
    ("snow", "Snow"),
    ("terracotta", "Terracotta"),
    ("night-queen", "Queen of Night"),
    ("midnight", "Midnight"),
];

/// A saved choice, or the default for one that is missing or unknown.
pub fn validated(id: Option<&str>) -> &'static str {
    id.and_then(|id| VARIANTS.iter().find(|(v, _)| *v == id)).map_or("default", |(v, _)| v)
}

/// The bundled picture's name, without `.png`.
pub fn file_name(id: &str) -> String {
    format!("MerlinAppIcon-{id}")
}

/// The icon whose picture stands for `id` in the Dock. The default is a
/// black tulip on white, and turns into Ink where macOS has icons dark:
/// always, or with the rest of the screen (`dark`).
pub fn shown<'a>(id: &'a str, theme: Option<&str>, dark: bool) -> &'a str {
    let wears_dark = theme.is_some_and(|t| t == "RegularDark" || (t == "RegularAutomatic" && dark));
    if id == "default" && wears_dark { "ink" } else { id }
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
        assert_eq!(validated(Some("cobalt")), "cobalt");
        assert_eq!(validated(Some("lapis")), "default");
        assert_eq!(validated(None), "default");
        assert_eq!(file_name("night-queen"), "MerlinAppIcon-night-queen");
    }

    #[test]
    fn tinted_and_clear_styles_keep_the_bundle_icon() {
        assert!(restyles_icons(Some("TintedDark")));
        assert!(restyles_icons(Some("ClearLight")));
        assert!(!restyles_icons(Some("Dark")));
        assert!(!restyles_icons(None));
    }

    #[test]
    fn only_the_default_follows_dark_icons() {
        assert_eq!(shown("default", None, true), "default");
        assert_eq!(shown("default", Some("RegularDark"), false), "ink");
        assert_eq!(shown("default", Some("RegularAutomatic"), true), "ink");
        assert_eq!(shown("default", Some("RegularAutomatic"), false), "default");
        assert_eq!(shown("poppy", Some("RegularDark"), true), "poppy");
    }
}
