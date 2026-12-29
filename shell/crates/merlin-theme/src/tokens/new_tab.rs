//! Native new tabs. Each design keeps its identity across the two resolved
//! window modes, from the toolbar surface down to the selected result, and
//! wears the Space's colour: the tables here are what each was drawn in, and
//! `colors` gives them in a Space's hue at the same brightness.
use super::{address_panel, geometry, shadow, space};
use crate::blend::{Blend, Hue, along};
use crate::space_tint::SpaceTint;
use crate::{Mode, Rgba};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub surface: Rgba,
    pub text: u32,
    pub placeholder: u32,
    pub caret: u32,
    pub selection: u32,
    pub secondary: u32,
}

/// How much of the Space's colour, at least, a page's backdrop lets through.
const WASH: f32 = 0.014;
const WASH_DARK: f32 = 0.024;

/// `0xRRGGBB` in the Space's hue.
fn worn(tint: SpaceTint, rgb: u32) -> u32 {
    packed(tint.wear(Rgba::hex(rgb)))
}

fn packed(ink: Rgba) -> u32 {
    u32::from_be_bytes([0, ink.r, ink.g, ink.b])
}

/// `0xRRGGBBAA` in the Space's hue.
fn worn_clear(tint: SpaceTint, rgba: u32) -> u32 {
    worn(tint, rgba >> 8) << 8 | rgba & 0xff
}

/// An accent: a light one, on a dark page, stays as colourful as it was.
fn accent(tint: SpaceTint, mode: Mode, ink: Rgba) -> Rgba {
    if mode.is_dark() { tint.shine(ink) } else { tint.wear(ink) }
}

impl Palette {
    fn wearing(self, tint: SpaceTint, mode: Mode) -> Self {
        Self {
            surface: tint.wash(self.surface, if mode.is_dark() { WASH_DARK } else { WASH }),
            text: worn(tint, self.text),
            placeholder: worn(tint, self.placeholder),
            caret: packed(accent(tint, mode, Rgba::hex(self.caret))),
            selection: worn_clear(tint, self.selection),
            secondary: worn(tint, self.secondary),
        }
    }
}

/// What lies between a page and its Space's colours: they are the window's
/// own, run on under the page and quieter there.
pub const fn veil(mode: Mode) -> Rgba {
    match mode {
        Mode::Light => Rgba::hexa(0xFFFFFF, 0x94),
        Mode::Dark => Rgba::hexa(0x0B0C10, 0x75),
    }
}

/// `color`, a Space's, as it is on its page.
pub fn veiled(color: Rgba, mode: Mode) -> Rgba {
    let veil = veil(mode);
    color.mix(veil.with_alpha(1.0), f64::from(veil.a))
}

/// The page's colour where words are the hardest to read on it.
pub fn plainest(blend: &Blend, mode: Mode) -> Rgba {
    let sign = if mode.is_dark() { 1.0 } else { -1.0 };
    let places = blend.picture(7, 5).map(|color| veiled(color, mode));
    places.max_by(|a, b| (sign * a.luminance()).total_cmp(&(sign * b.luminance()))).unwrap_or(veil(mode).with_alpha(1.0))
}

/// The light round the field: a fine bright line, and the soft one that
/// falls from it.
pub mod light {
    use super::{Hue, Mode, Rgba, shadow};
    pub const LINE: f32 = 1.8;
    pub const HALO: f32 = 10.;
    pub const FALL: shadow::Shadow = shadow::Shadow { offset_y: 0., radius: 11., opacity: 0.95 };
    /// The pieces each half of a long edge, a corner and a short edge are drawn in.
    pub const ALONG: usize = 24;
    pub const CORNER: usize = 8;
    pub const SIDE: usize = 3;

    /// Its colour where it is `power` bright, 0 to 1.
    pub fn ink(mode: Mode, hue: Hue, power: f32) -> Rgba {
        let light = if mode.is_dark() { 0.77 } else { 0.64 };
        hue.ink(light + 0.07 * power * power, 1.3).with_alpha(power)
    }
}

/// How far a new tab's field rises, and how small it starts.
pub const FIELD_RISE: f32 = 8.;
pub const FIELD_SCALE: f32 = 0.985;

/// Merlin's tulip in a Space's colours. Its petals are in the order they lie
/// over one another: the middle one, the left and the right.
pub mod tulip {
    use super::{Hue, Mode, Rgba, along};
    use crate::blend::{RIM, eased_in};
    use crate::space_tint::from_oklab;

    /// The foot of the flower, where its petals turn, in the logo's own
    /// 1024 units.
    pub const FOOT: (f32, f32) = (512., 752.);
    /// The flower's height in them, from its foot.
    pub const HEIGHT: f32 = 590.;
    /// How far a petal turns to shut, in degrees, and the middle one drops.
    pub const SHUT: f32 = 20.;
    pub const DROP: f32 = 40.;
    /// What the left and right petals move by as they do, to stay together.
    pub const GATHER: [(f32, f32); 2] = [(-42., -1.), (22., -9.)];

    /// One paint in OKLab: dark, plain, light, cooler and warmer.
    pub type Paint = [[f32; 3]; 5];

    /// The petals' colours: the Space's own, left to right, each a little
    /// round the wheel so that one colour still makes a flower of several.
    pub fn petals(ramp: &[Hue; 3]) -> [Hue; 3] {
        [along(ramp, 0.5).turned(-7.), along(ramp, 0.08).turned(-3.), along(ramp, 0.92).turned(13.)]
    }

    /// How light petal `index` is, and how much of its colour's richness it
    /// has. Yellow turns olive when it is dark, so it keeps its light.
    fn tone(mode: Mode, index: usize, hue: Hue) -> (f32, f32) {
        let (light, share) = match mode {
            Mode::Dark => [(0.53, 1.02), (0.665, 1.04), (0.79, 0.82)],
            Mode::Light => [(0.47, 1.02), (0.6, 1.06), (0.735, 0.88)],
        }[index];
        const YELLOW: f32 = 100.;
        let yellow = (hue.degrees() - YELLOW).to_radians().cos().max(0.).powi(3) * (hue.rich() * 1.6).min(1.);
        (light + 0.3 * yellow * (1.1 - light), share)
    }

    /// Petal `index` in one colour.
    pub fn ink(mode: Mode, index: usize, hue: Hue) -> Rgba {
        let (light, share) = tone(mode, index, hue);
        hue.ink(light, share)
    }

    /// Petal `index` in the five mixes its brush strokes are made of.
    pub fn paint(mode: Mode, index: usize, hue: Hue) -> Paint {
        let (light, share) = tone(mode, index, hue);
        let (rich, turn) = (hue.rich() * RIM * share, hue.degrees());
        // Warmer is towards orange, by the short way round.
        const WARM: f32 = 70.;
        const TURN: f32 = 22.;
        let way = (WARM - turn + 540.).rem_euclid(360.) - 180.;
        let sign = if way < 0. { -1. } else { 1. };
        let mixed = |light: f32, share: f32, turn: f32| {
            let (sin, cos) = turn.to_radians().sin_cos();
            eased_in([light, rich * share * cos, rich * share * sin])
        };
        [
            mixed(light * 0.8, 0.98, turn),
            mixed(light, 1., turn),
            mixed(light + (0.985 - light) * 0.46, 0.8, turn),
            mixed(light * 0.97, 0.95, turn - sign * TURN),
            mixed((light * 1.03).min(0.97), 1.02, turn + sign * way.abs().min(TURN)),
        ]
    }

    /// The light the field throws up on it, linear.
    pub fn lamp(hue: Hue) -> [f32; 3] {
        from_oklab(eased_in([0.86, hue.x * RIM * 0.7, hue.y * RIM * 0.7]))
    }

    /// How much of that light reaches it.
    pub fn lit(mode: Mode) -> f32 {
        if mode.is_dark() { 0.75 } else { 0.4 }
    }

    /// The shade it casts on the page behind it.
    pub fn cast(mode: Mode, hue: Hue) -> Rgba {
        if mode.is_dark() { hue.ink(0.1, 0.5).with_alpha(0.55) } else { hue.ink(0.42, 0.9).with_alpha(0.26) }
    }

    /// The stem of the small one: green, leaning to the Space's own.
    pub fn stem(mode: Mode, hue: Hue) -> Rgba {
        let green = Hue::at(152., 0.42 * (hue.rich() * 2.4).min(1.));
        green.towards(hue, 0.16).ink(if mode.is_dark() { 0.6 } else { 0.5 }, 0.95)
    }
}

/// The desktop, native text field and private-window note. The raised
/// dialog and its inset controls use the same mode in `merlin98`.
pub fn retro(mode: Mode, tint: SpaceTint) -> Palette {
    retro_drawn(mode).wearing(tint, mode)
}

fn retro_drawn(mode: Mode) -> Palette {
    match mode {
        Mode::Light => Palette {
            surface: Rgba::hex(0x008080),
            text: 0x000000,
            placeholder: 0x6a6a6a,
            caret: 0x000000,
            selection: 0x00008038,
            secondary: 0xffffff,
        },
        Mode::Dark => Palette {
            surface: Rgba::hex(0x063c40),
            text: 0xf1f4fa,
            placeholder: 0xaab8cb,
            caret: 0xf1f4fa,
            selection: 0x589aff70,
            secondary: 0xd4efea,
        },
    }
}

/// Preserve the original Merlin input's center line independent of artwork and suggestions.
pub fn field_center(height: f32) -> f32 {
    let top = (height * 0.36).round().max(space::XL + geometry::START_MARK);
    top + space::SM + geometry::NEW_TAB_INPUT / 2.
}

pub const GO_SIZE: f32 = 34.;
pub fn go_hover(mode: Mode) -> u32 {
    if mode.is_dark() { 0xffffff24 } else { 0x14244715 }
}
pub const COMPACT_WIDTH: f32 = 390.;
/// Space for a compact search field and its controls alongside the sidebar.
pub const MIN_PAGE_WIDTH: f32 = 300.;
pub const MERLIN98_WIDTH: f32 = 618.;
pub mod echo {
    use super::{Mode, Palette, Rgba, SpaceTint, address_panel, shadow};
    pub const WIDTH: f32 = 510.;
    pub const HEIGHT: f32 = 58.;
    pub const MARK_MIN: f32 = 84.;
    pub const MARK_MAX: f32 = 116.;
    /// The flower's height for a mark this wide, how much of it is behind the
    /// field, and how much further it goes in while someone types.
    pub const MARK_SIZE: f32 = 0.95;
    pub const MARK_TUCK: f32 = 0.19;
    pub const MARK_SINK: f32 = 0.17;
    /// Room over it for a petal to swing, and its shade.
    pub const MARK_ROOM: f32 = 24.;
    /// How wide it can be pressed.
    pub const MARK_PRESS: f32 = 1.1;
    /// The field is a panel like the address field's, a size up: its icon and
    /// its rows' icons are in the middle of `ICON`, and its text and their
    /// titles start at `TEXT`.
    pub const RADIUS: f32 = address_panel::RADIUS;
    pub const ICON: f32 = 32.;
    /// The box those icons are in the middle of.
    pub const LEAD: f32 = 2. * ICON;
    pub const TEXT: f32 = 58.;
    pub const ROW: f32 = 38.;
    pub const GLYPH: f32 = 15.;
    /// How large the icon before the text comes in, and the one before it leaves.
    pub const LEAD_FROM: f32 = 0.7;
    /// How much of the flower's picture, over the field's edge and behind it,
    /// the glass can see: past where it stops blurring, and the whole foot.
    pub const SEEN: f32 = 40.;
    pub const BEHIND: f32 = 56.;
    pub const PROMPT: f32 = 22.;
    pub const STROKE: f32 = 1.9;
    pub const EDGE: f32 = 1.;
    pub const LINE: f32 = 23.;
    pub const SHADOW: shadow::Shadow = shadow::Shadow { offset_y: 14., radius: 18., opacity: 0.13 };

    #[derive(Clone, Copy, Debug)]
    pub struct Colors {
        pub page: Palette,
        /// The field without glass, and its edge: clear enough for the
        /// page's colours.
        pub field: Rgba,
        pub border: Rgba,
        pub focused: Rgba,
        pub shadow: Rgba,
        /// What is in it, on that.
        pub text: Rgba,
        pub detail: Rgba,
        pub symbol: Rgba,
        pub active: Rgba,
        pub highlight: Rgba,
    }

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0xf4f6fb),
            text: 0x182338,
            placeholder: 0x656e80,
            caret: 0x315cce,
            selection: 0x467afa40,
            secondary: 0x596378,
        },
        field: Rgba::hexa(0xffffff, 0xd1),
        border: Rgba::hexa(0x191b1f, 0x1f),
        focused: Rgba::hexa(0x191b1f, 0x33),
        shadow: Rgba::hex(0x415384),
        text: Rgba::hex(0x2a3448),
        detail: Rgba::hex(0x626e83),
        symbol: Rgba::hex(0x748098),
        active: Rgba::hex(0x132d60),
        highlight: Rgba::hex(0xdbe8ff),
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0x101115),
            text: 0xf7f9ff,
            placeholder: 0xb4b5be,
            caret: 0x9abfff,
            selection: 0x7794ff66,
            secondary: 0xa7a8b1,
        },
        field: Rgba::hexa(0xffffff, 0x14),
        border: Rgba::hexa(0xffffff, 0x1f),
        focused: Rgba::hexa(0xffffff, 0x38),
        shadow: Rgba::BLACK,
        text: Rgba::hex(0xe0e1e7),
        detail: Rgba::hex(0xb3b7c1),
        symbol: Rgba::hex(0xa4a8b4),
        active: Rgba::hex(0xf7fbff),
        highlight: Rgba::hex(0x324362),
    };

    pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
        let own = if mode.is_dark() { DARK } else { LIGHT };
        Colors {
            page: own.page.wearing(tint, mode),
            field: own.field,
            border: tint.wear(own.border),
            focused: tint.wear(own.focused),
            shadow: tint.wear(own.shadow),
            text: tint.wear(own.text),
            detail: tint.wear(own.detail),
            symbol: tint.wear(own.symbol),
            active: tint.wear(own.active),
            highlight: tint.wear(own.highlight),
        }
    }
}

pub mod keycap {
    use super::{Mode, Palette, Rgba, SpaceTint, accent, worn};

    #[derive(Clone, Copy, Debug)]
    pub struct Colors {
        pub page: Palette,
        pub tray: [u32; 2],
        pub rim: Rgba,
        pub edge: Rgba,
        pub text: Rgba,
        pub detail: Rgba,
        pub active: Rgba,
        pub digit: Rgba,
        pub face: [u32; 2],
        pub base: Rgba,
        /// The key that opens the chosen result, as the Go key.
        pub action: [u32; 2],
        pub action_base: Rgba,
    }

    const ACTION: [u32; 2] = [0x446fff, 0x244bec];
    const ACTION_BASE: Rgba = Rgba::hex(0x0927a7);

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0xeae9e6),
            text: 0x363532,
            placeholder: 0x706e68,
            caret: 0x244bdd,
            selection: 0x3664ff40,
            secondary: 0x595854,
        },
        tray: [0xfaf9f5, 0xf8f7f2],
        rim: Rgba::WHITE,
        edge: Rgba::hex(0xd9d6ce),
        text: Rgba::hex(0x423f3a),
        detail: Rgba::hex(0x706c64),
        active: Rgba::hex(0x2148d9),
        digit: Rgba::hex(0x6a675f),
        face: [0xf4f2ec, 0xfffefa],
        base: Rgba::hex(0xc6c2b9),
        action: ACTION,
        action_base: ACTION_BASE,
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0x17181b),
            text: 0xf4f4f5,
            placeholder: 0xbcbec5,
            caret: 0x98b5ff,
            selection: 0x638dff59,
            secondary: 0xb5b7bf,
        },
        tray: [0x292b30, 0x25272c],
        rim: Rgba::hex(0x45474e),
        edge: Rgba::hex(0x0f1013),
        text: Rgba::hex(0xececf1),
        detail: Rgba::hex(0xadafb9),
        active: Rgba::hex(0x98b5ff),
        digit: Rgba::hex(0xe9eaf0),
        face: [0x494c56, 0x393c44],
        base: Rgba::hex(0x17181c),
        action: ACTION,
        action_base: ACTION_BASE,
    };

    pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
        let own = if mode.is_dark() { DARK } else { LIGHT };
        let all = |inks: [u32; 2]| inks.map(|ink| worn(tint, ink));
        Colors {
            page: own.page.wearing(tint, mode),
            tray: all(own.tray),
            rim: tint.wear(own.rim),
            edge: tint.wear(own.edge),
            text: tint.wear(own.text),
            detail: tint.wear(own.detail),
            active: accent(tint, mode, own.active),
            digit: tint.wear(own.digit),
            face: all(own.face),
            base: tint.wear(own.base),
            action: all(own.action),
            action_base: tint.wear(own.action_base),
        }
    }
}

pub mod signal {
    use super::{Mode, Palette, Rgba, SpaceTint, worn};

    #[derive(Clone, Copy, Debug)]
    pub struct Colors {
        pub page: Palette,
        pub text: Rgba,
        pub detail: Rgba,
        pub dot: u32,
        pub line: u32,
    }

    const LIGHT: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0xf0f5eb),
            text: 0x162e20,
            placeholder: 0x526755,
            caret: 0x236b33,
            selection: 0x58ab5644,
            secondary: 0x516556,
        },
        text: Rgba::hex(0x263e2e),
        detail: Rgba::hex(0x536855),
        dot: 0x809583,
        line: 0x7d977b,
    };

    const DARK: Colors = Colors {
        page: Palette {
            surface: Rgba::hex(0x0c110f),
            text: 0xe7f2e8,
            placeholder: 0x99a59c,
            caret: 0xc1fb88,
            selection: 0xa5f17044,
            secondary: 0x99a59c,
        },
        text: Rgba::hex(0xd3ddd4),
        detail: Rgba::hex(0x93a498),
        dot: 0x546056,
        line: 0x597257,
    };

    pub fn colors(mode: Mode, tint: SpaceTint) -> Colors {
        let own = if mode.is_dark() { DARK } else { LIGHT };
        Colors {
            page: own.page.wearing(tint, mode),
            text: tint.wear(own.text),
            detail: tint.wear(own.detail),
            dot: worn(tint, own.dot),
            line: worn(tint, own.line),
        }
    }

    pub const COLUMNS: f32 = 70.;
    pub const ROWS: f32 = 17.;
    pub const DOT_DIAMETER: f32 = 0.792;
    pub const WIDTH: f32 = 560.;
    pub const RESULT_WIDTH: f32 = 460.;
    pub const DISPLAY_WIDTH: f32 = 380.;
    pub const HEIGHT: f32 = 54.;
    pub const SIZE: f32 = 19.;
    pub const INSET: f32 = 43.;
    pub const LIFT: f32 = 10.;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blend::{PLUMAGES, ramp};
    use crate::color::contrast_ratio;
    use crate::tokens::merlin98;

    /// The nine Space colours, the wildest mixes, and none.
    fn tints() -> Vec<SpaceTint> {
        let nine = [0x8E8E93, 0xD37B8B, 0xC1575C, 0xD87249, 0xE3AC38, 0x3EB489, 0x4691C3, 0x7873AF, 0xC07A98];
        let wild = [0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0x000000, 0xFFFFFF];
        nine.into_iter().chain(wild).map(|space| SpaceTint::of(Rgba::hex(space))).chain([SpaceTint::GREY]).collect()
    }

    /// `over`, as clear as it is, on `under`.
    fn on(over: Rgba, under: Rgba) -> Rgba {
        under.mix(over.with_alpha(1.0), f64::from(over.a))
    }

    /// The places of a page where Echo's field can be, for every blend at
    /// its faintest and strongest, and for one wild colour.
    fn backdrops(mode: Mode) -> Vec<(SpaceTint, Rgba)> {
        let birds = PLUMAGES.iter().map(|bird| (bird.hues().collect::<Vec<_>>(), bird.angle));
        let wild = [0xFFFF00, 0x0000FF, 0x00FF00].map(|rgb| (vec![Hue::of(Rgba::hex(rgb))], 135.0));
        birds
            .chain(wild)
            .flat_map(|(hues, angle)| {
                let tint = SpaceTint::of(hues[0].solid());
                [0.0, 0.5, 1.0].into_iter().flat_map(move |strength| {
                    let blend = Blend::new(&hues, angle, strength, mode);
                    blend.picture(9, 7).map(|color| (tint, veiled(color, mode))).collect::<Vec<_>>()
                })
            })
            .collect()
    }

    #[test]
    fn words_on_a_page_of_a_blend_and_in_its_clear_field_can_be_read() {
        for mode in [Mode::Light, Mode::Dark] {
            // The hardest place to read each, and by how much.
            let mut worst = [f64::INFINITY; 6];
            for (tint, page) in backdrops(mode) {
                let echo = echo::colors(mode, tint);
                let field = on(echo.field, page);
                let inks = [
                    contrast_ratio(Rgba::hex(echo.page.text), field),
                    contrast_ratio(Rgba::hex(echo.page.placeholder), field),
                    contrast_ratio(echo.text, field),
                    contrast_ratio(echo.detail, field),
                    contrast_ratio(Rgba::hex(echo.page.secondary), page),
                    // A caret is a shape, not words.
                    contrast_ratio(Rgba::hex(echo.page.caret), field) * 1.5,
                ];
                worst = std::array::from_fn(|i| worst[i].min(inks[i]));
            }
            assert!(
                worst.iter().all(|contrast| *contrast >= 4.5),
                "{mode:?}: text, placeholder, result, detail, secondary, caret {worst:.2?}"
            );
        }
    }

    #[test]
    fn a_tulip_of_one_colour_still_has_petals_of_several() {
        let one = ramp(&[Hue::at(220., 0.7)]);
        for mode in [Mode::Light, Mode::Dark] {
            let hues = tulip::petals(&one);
            let inks: [Rgba; 3] = std::array::from_fn(|i| tulip::ink(mode, i, hues[i]));
            assert!(inks[0] != inks[1] && inks[1] != inks[2]);
            // The front petal is the lightest and the one behind the darkest.
            assert!(inks[0].luminance() < inks[1].luminance() && inks[1].luminance() < inks[2].luminance());
        }
    }

    #[test]
    fn a_petals_paint_runs_from_dark_to_light() {
        for hue in [Hue::GREY, Hue::at(20., 0.8), Hue::at(100., 1.), Hue::at(260., 0.9)] {
            let [dark, plain, light, ..] = tulip::paint(Mode::Dark, 1, hue);
            assert!(dark[0] < plain[0] && plain[0] < light[0], "{hue:?}");
        }
    }

    #[test]
    fn every_design_changes_with_the_window_and_keeps_its_field_readable() {
        for tint in tints() {
            let pages = |mode| {
                [
                    echo::colors(mode, tint).page,
                    keycap::colors(mode, tint).page,
                    retro(mode, tint),
                    signal::colors(mode, tint).page,
                ]
            };
            for (light, dark) in pages(Mode::Light).into_iter().zip(pages(Mode::Dark)) {
                assert!(light.surface.luminance() > dark.surface.luminance());
                assert_ne!(light.selection, dark.selection);
                assert_ne!(light.caret, dark.caret);
            }
            for mode in [Mode::Light, Mode::Dark] {
                let [echo, keys, desktop, signal] = pages(mode);
                // Sample the lower-contrast end of each baked key face.
                let key_face = tint.wear(Rgba::hex(if mode.is_dark() { 0x42454e } else { 0xf4f2ec }));
                for (page, field) in [
                    (echo, on(echo::colors(mode, tint).field, echo.surface)),
                    (keys, key_face),
                    (desktop, merlin98::colors(mode, tint).field),
                    (signal, signal.surface),
                ] {
                    assert!(contrast_ratio(Rgba::hex(page.text), field) >= 4.5, "{tint:?} {page:?}");
                    assert!(contrast_ratio(Rgba::hex(page.placeholder), field) >= 4.5, "{tint:?} {page:?}");
                    assert!(contrast_ratio(Rgba::hex(page.caret), field) >= 3., "{tint:?} {page:?}");
                    assert!(contrast_ratio(Rgba::hex(page.secondary), page.surface) >= 4.5, "{tint:?} {page:?}");
                }
            }
        }
    }

    #[test]
    fn suggestions_stay_readable_on_both_ends_of_each_gradient() {
        for tint in tints() {
            for mode in [Mode::Light, Mode::Dark] {
                let echo = echo::colors(mode, tint);
                let keys = keycap::colors(mode, tint);
                let signal = signal::colors(mode, tint);
                let check = |background, colors: &[Rgba]| {
                    for &ink in colors {
                        assert!(contrast_ratio(ink, background) >= 4.5, "{tint:?}: {ink:?} on {background:?}");
                    }
                };
                check(on(echo.field, echo.page.surface), &[echo.text, echo.detail]);
                check(signal.page.surface, &[signal.text, signal.detail, Rgba::hex(signal.page.caret)]);
                check(echo.highlight, &[echo.active, echo.text]);
                for end in 0..2 {
                    check(Rgba::hex(keys.tray[end]), &[keys.text, keys.detail, keys.active]);
                    check(Rgba::hex(keys.face[end]), &[keys.digit]);
                }
            }
        }
    }

    #[test]
    fn each_space_has_a_page_of_its_own() {
        let spaces = tints();
        for mode in [Mode::Light, Mode::Dark] {
            let pages = |tint| {
                [
                    echo::colors(mode, tint).page,
                    keycap::colors(mode, tint).page,
                    retro(mode, tint),
                    signal::colors(mode, tint).page,
                ]
            };
            for (n, &one) in spaces[..9].iter().enumerate() {
                for &other in &spaces[n + 1..9] {
                    for (a, b) in pages(one).into_iter().zip(pages(other)) {
                        assert_ne!(a.surface, b.surface);
                        // Merlin 98's caret is plain black or white.
                        assert!(a.caret != b.caret || [0, 0xffffff].contains(&a.caret) || mode.is_dark());
                    }
                }
            }
        }
    }

    #[test]
    fn search_center_matches_the_original_new_tab_card() {
        // The previous card began at 36% of the page, with room for the mark
        // above it on short pages. The 52pt field had 8pt of top padding.
        for (height, center) in [(240., 137.), (600., 250.), (831., 333.), (1024., 403.)] {
            assert_eq!(field_center(height), center);
        }
    }
}

/// Suggestion layout.
pub mod results {
    use crate::tokens::shadow::Shadow;
    pub const STEP: f32 = 41.;
    pub const INSET: f32 = 9.;
    pub const GUTTER: f32 = 13.;
    pub const RADIUS: f32 = 10.;

    pub const TRAY_GAP: f32 = 18.;
    pub const TRAY_RADIUS: f32 = 17.;
    pub const TRAY_SHADOW: Shadow = Shadow { offset_y: 9., radius: 14., opacity: 0.13 };
    pub const KEY_STEP: f32 = 45.;
    pub const KEY_SHADOW: Shadow = Shadow { offset_y: 3., radius: 1., opacity: 1. };
    pub const KEY_WIDTH: f32 = 26.;
    pub const KEY_RADIUS: f32 = 6.;
    pub const KEY_SIZE: f32 = 15.5;
    pub const KEY_GAP: f32 = 14.;

    pub const RETRO_STEP: f32 = 38.;
    pub const RETRO_COMPACT: f32 = 35.;

    pub const LED_PITCH: f32 = 6.;
    pub const LED_SIZE: f32 = 2.8;
}
