//! The colours a Space can take: the nine Ardia offers, in its order. A
//! Space always wears one, or its own mix that started from one.

use merlin_protocol::vocabulary::AppearanceAccent as Accent;

use crate::spaces::Space;
use crate::workspace_theme::{WorkspaceTheme, to_hsl};

/// A colour to choose for a Space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpaceColour {
    pub name: &'static str,
    pub hex: &'static str,
    /// Merlin's own highlights (buttons, focus rings, selected text) beside it.
    pub accent: Accent,
}

impl SpaceColour {
    /// The colour on its own, as a swatch gives it.
    pub fn theme(&self) -> WorkspaceTheme {
        WorkspaceTheme::new(self.hex)
    }
}

const fn colour(name: &'static str, hex: &'static str, accent: Accent) -> SpaceColour {
    SpaceColour { name, hex, accent }
}

/// Every colour, in the order shown.
pub const SPACE_COLOURS: [SpaceColour; 9] = [
    colour("Neutral", "#8E8E93", Accent::Graphite),
    colour("Pink", "#D37B8B", Accent::Rose),
    colour("Red", "#C1575C", Accent::Ruby),
    colour("Orange", "#D87249", Accent::Iris),
    colour("Yellow", "#E3AC38", Accent::Gold),
    colour("Green", "#3EB489", Accent::Fern),
    colour("Blue", "#4691C3", Accent::Ocean),
    colour("Purple", "#7873AF", Accent::Indigo),
    colour("Plum", "#C07A98", Accent::Rose),
];

/// The colours new Spaces take in turn: neighbours never look alike.
const NEW_SPACES: [&str; 7] = ["Blue", "Green", "Orange", "Purple", "Red", "Yellow", "Pink"];

/// The colour with this name.
pub fn named(name: &str) -> Option<&'static SpaceColour> {
    SPACE_COLOURS.iter().find(|colour| colour.name == name)
}

/// The colour a new Space takes beside `spaces`: the next in turn that none
/// of them wears, or simply the next once they are all taken.
pub fn for_new_space(spaces: &[Space], accent: Accent) -> &'static SpaceColour {
    let turn = |by: usize| named(NEW_SPACES[(spaces.len() + by) % NEW_SPACES.len()]).expect("a colour to choose");
    let taken = |colour: &SpaceColour| spaces.iter().any(|space| worn(space.theme.as_ref(), accent).0 == colour);
    (0..NEW_SPACES.len()).map(turn).find(|colour| !taken(colour)).unwrap_or_else(|| turn(0))
}

/// Below this much saturation a colour reads as grey.
const GREY: f64 = 0.12;

/// The colour `hex` is closest to, by its hue. A grey is Neutral.
pub fn closest(hex: &str) -> &'static SpaceColour {
    let (hue, saturation, _) = to_hsl(hex);
    if saturation < GREY {
        return &SPACE_COLOURS[0];
    }
    let away = |colour: &SpaceColour| {
        let turn = (to_hsl(colour.hex).0 - hue).abs();
        turn.min(360.0 - turn)
    };
    SPACE_COLOURS[1..].iter().min_by(|a, b| away(a).total_cmp(&away(b))).expect("there are colours to choose from")
}

/// The colour a Space wears, and whether it was mixed further. One without
/// its own takes the colour beside Merlin's accent.
pub fn worn(theme: Option<&WorkspaceTheme>, accent: Accent) -> (&'static SpaceColour, bool) {
    match theme {
        Some(theme) => {
            let first = theme.stops.first().map_or("", String::as_str);
            let exact = SPACE_COLOURS.iter().find(|colour| colour.hex.eq_ignore_ascii_case(first));
            let colour = exact.unwrap_or_else(|| closest(first));
            (
                colour,
                *theme != WorkspaceTheme { stops: theme.stops.clone(), ..colour.theme() }
                    || exact.is_none()
                    || theme.stops.len() > 1,
            )
        }
        None => (beside(accent), false),
    }
}

/// The colour that goes with one of Merlin's accents.
pub fn beside(accent: Accent) -> &'static SpaceColour {
    let name = match accent {
        Accent::Graphite => "Neutral",
        Accent::Fern | Accent::Teal => "Green",
        Accent::Ocean => "Blue",
        Accent::Iris => "Orange",
        Accent::Gold => "Yellow",
        Accent::Indigo | Accent::Lavender => "Purple",
        Accent::Rose => "Pink",
        Accent::Ruby => "Red",
    };
    named(name).expect("every accent has a colour beside it")
}

/// The colour `by` places along from `from`, round either end.
pub fn along(from: &SpaceColour, by: isize) -> &'static SpaceColour {
    let at = SPACE_COLOURS.iter().position(|colour| colour == from).unwrap_or(0) as isize;
    &SPACE_COLOURS[(at + by).rem_euclid(SPACE_COLOURS.len() as isize) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_is_its_own_closest() {
        for colour in &SPACE_COLOURS {
            assert_eq!(closest(colour.hex), colour);
            assert_eq!(worn(Some(&colour.theme()), Accent::Ocean), (colour, false));
        }
    }

    #[test]
    fn colours_saved_by_older_versions_find_a_place() {
        // Ocean, Sage, Ember and Graphite, as dark Spaces kept them.
        for (hex, name) in [("#2F5266", "Blue"), ("#3C5A4C", "Green"), ("#6B4232", "Orange"), ("#575757", "Neutral")] {
            let (colour, edited) = worn(Some(&WorkspaceTheme::new(hex)), Accent::Ocean);
            assert_eq!((colour.name, edited), (name, true), "{hex}");
        }
        assert_eq!(worn(None, Accent::Ruby), (named("Red").unwrap(), false));
    }

    #[test]
    fn a_mix_is_edited_until_it_is_the_colour_alone() {
        let blue = named("Blue").unwrap();
        let mut theme = blue.theme();
        theme.intensity = 0.9;
        assert_eq!(worn(Some(&theme), Accent::Ocean), (blue, true));
        assert_eq!(worn(Some(&blue.theme().with_added("#ffffff".into())), Accent::Ocean), (blue, true));
        assert_eq!(worn(Some(&WorkspaceTheme::new("#4691c3")), Accent::Ocean), (blue, false), "however it is written");
    }

    #[test]
    fn new_spaces_take_turns_and_the_arrows_go_round() {
        let mut spaces = Vec::new();
        let mut names = Vec::new();
        for n in 0..8 {
            let colour = for_new_space(&spaces, Accent::Ocean);
            names.push(colour.name);
            let mut space = Space::new(format!("s{n}"), "Space", "house");
            space.theme = Some(colour.theme());
            spaces.push(space);
        }
        assert_eq!(names, ["Blue", "Green", "Orange", "Purple", "Red", "Yellow", "Pink", "Blue"]);
        // A first Space with no colour of its own looks blue, so the second
        // isn't; and one already green leaves that out too.
        let plain = Space::new("home", "Home", "house");
        let mut green = Space::new("work", "Work", "house");
        green.theme = Some(named("Green").unwrap().theme());
        assert_eq!(for_new_space(std::slice::from_ref(&plain), Accent::Ocean).name, "Green");
        assert_eq!(for_new_space(&[green], Accent::Ocean).name, "Orange");
        assert_eq!(along(&SPACE_COLOURS[0], -1).name, "Plum");
        assert_eq!(along(named("Plum").unwrap(), 1).name, "Neutral");
        assert_eq!(along(named("Red").unwrap(), 1).name, "Orange");
    }
}
