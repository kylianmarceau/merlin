//! Mixing a Space's colours on the wheel: what moving one does to the
//! others, a colour more or less, and a throw of the dice.

use merlin_state::workspace_theme::{MOST_STOPS, WorkspaceTheme};
use merlin_theme::Rgba;
use merlin_theme::blend::{Hue, Plumage};

/// This near the middle a colour has no hue to turn the others by.
const MIDDLE: f32 = 0.06;

/// The first colour leads: at `to`, the others have turned as far as it has
/// from where they were with it, and keep their distance.
pub fn led(from: &[Hue], to: Hue) -> Vec<Hue> {
    let Some((first, rest)) = from.split_first() else { return Vec::new() };
    let (turn, grow) =
        if first.rich() > MIDDLE { (to.degrees() - first.degrees(), (to.rich() / first.rich()).min(4.0)) } else { (0.0, 1.0) };
    let follow = |hue: &Hue| Hue::at(hue.degrees() + turn, (hue.rich() * grow).min(1.0));
    std::iter::once(to).chain(rest.iter().map(follow)).collect()
}

/// `stops` with colour `index` moved to `to`.
pub fn moved(from: &[Hue], index: usize, to: Hue) -> Vec<Hue> {
    if index == 0 {
        return led(from, to);
    }
    from.iter().enumerate().map(|(i, hue)| if i == index { to } else { *hue }).collect()
}

/// One colour more, to one side of the first and then to the other.
pub fn added(stops: &[Hue]) -> Option<Vec<Hue>> {
    let first = *stops.first().filter(|_| stops.len() < MOST_STOPS)?;
    let base = if first.rich() < 2.0 * MIDDLE { Hue::at(0.0, 0.6) } else { first };
    let next = base.turned(if stops.len() == 1 { 62.0 } else { -58.0 });
    Some(stops.iter().copied().chain([next]).collect())
}

/// Colours that go together, by where the others are from the first.
const HARMONIES: [&[f32]; 6] = [&[40.0, 80.0], &[62.0, -58.0], &[120.0, 240.0], &[150.0, 185.0], &[28.0, 200.0], &[75.0]];

/// Any of them from anywhere, and which way they run. `dice` gives a number
/// from 0 to 1 each time it is asked.
pub fn shuffled(mut dice: impl FnMut() -> f32) -> (Vec<Hue>, f64) {
    let (hue, rich) = (dice() * 360.0, 0.55 + dice() * 0.35);
    let harmony = HARMONIES[((dice() * HARMONIES.len() as f32) as usize).min(HARMONIES.len() - 1)];
    let mut stops = vec![Hue::at(hue, rich)];
    stops.extend(harmony.iter().map(|by| Hue::at(hue + by, (rich + (dice() - 0.5) * 0.3).clamp(0.3, 0.95))));
    (stops, f64::from(100.0 + (dice() * 60.0).round()))
}

/// Dice good enough for colours.
pub fn dice(seed: u64) -> impl FnMut() -> f32 {
    let mut state = seed | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// `hues` as a Space keeps them.
pub fn kept(hues: &[Hue]) -> Vec<String> {
    hues.iter().map(|hue| hue.solid().to_hex().to_lowercase()).collect()
}

/// `wears` in a bird's colours. How strong they are and their texture stay.
pub fn plumed(wears: &WorkspaceTheme, bird: &Plumage) -> WorkspaceTheme {
    let hues: Vec<Hue> = bird.hues().collect();
    WorkspaceTheme { stops: kept(&hues), angle: bird.angle, ..wears.clone() }
}

/// Whether `wears` has a bird's colours on, however strong.
pub fn wears_plumage(wears: &WorkspaceTheme, bird: &Plumage) -> bool {
    let hues: Vec<Hue> = bird.hues().collect();
    wears.stops.len() == hues.len() && wears.stops.iter().zip(kept(&hues)).all(|(a, b)| a.eq_ignore_ascii_case(&b))
}

/// Whether `wears` is the one colour `hex`.
pub fn wears_only(wears: &WorkspaceTheme, hex: &str) -> bool {
    matches!(wears.stops.as_slice(), [stop] if Rgba::parse(stop) == Rgba::parse(hex))
}

#[cfg(test)]
mod tests {
    use merlin_theme::blend::PLUMAGES;

    use super::*;

    fn near(a: Hue, b: Hue) -> bool {
        (a.x - b.x).hypot(a.y - b.y) < 1e-3
    }

    #[test]
    fn the_others_turn_with_the_first_and_keep_their_distance() {
        let from = [Hue::at(10.0, 0.8), Hue::at(70.0, 0.4), Hue::at(300.0, 0.8)];
        let to = led(&from, Hue::at(100.0, 0.4));
        assert!(near(to[1], Hue::at(160.0, 0.2)) && near(to[2], Hue::at(30.0, 0.4)));
        let far = led(&from, Hue::at(10.0, 1.0));
        assert!(far.iter().all(|hue| hue.rich() <= 1.0 + 1e-6));
        let grey = [Hue::GREY, Hue::at(70.0, 0.4)];
        assert!(near(led(&grey, Hue::at(200.0, 0.9))[1], grey[1]), "a grey has nothing to turn them by");
        let second = moved(&from, 1, Hue::at(0.0, 1.0));
        assert_eq!((second[0], second[2]), (from[0], from[2]), "only the first leads");
    }

    #[test]
    fn there_is_room_for_three() {
        let one = vec![Hue::at(200.0, 0.7)];
        let two = added(&one).unwrap();
        let three = added(&two).unwrap();
        assert!(near(two[1], Hue::at(262.0, 0.7)) && near(three[2], Hue::at(142.0, 0.7)));
        assert_eq!(added(&three), None);
        assert!(added(&[Hue::GREY]).unwrap()[1].rich() > 0.5, "beside a grey it is a colour");
    }

    #[test]
    fn a_throw_always_gives_colours() {
        for seed in 0..200 {
            let (stops, angle) = shuffled(dice(seed * 7919));
            assert!((2..=3).contains(&stops.len()) && (0.0..=360.0).contains(&angle));
            assert!(stops.iter().all(|hue| (0.29..=0.96).contains(&hue.rich())), "{stops:?}");
        }
        assert_ne!(shuffled(dice(3)).0, shuffled(dice(4)).0);
    }

    #[test]
    fn a_birds_colours_go_on_and_are_known_again() {
        let plain = WorkspaceTheme { intensity: 0.9, texture: "denim".into(), ..WorkspaceTheme::new("#4691C3") };
        for bird in &PLUMAGES {
            let on = plumed(&plain, bird);
            assert!(wears_plumage(&on, bird), "{}", bird.name);
            assert_eq!((on.intensity, on.texture.as_str()), (0.9, "denim"));
            assert!(on.stops.iter().all(|stop| Rgba::parse_opaque_hex(stop).is_some()), "{} can be saved", bird.name);
            assert_eq!(PLUMAGES.iter().filter(|other| wears_plumage(&plumed(&plain, bird), other)).count(), 1);
        }
        assert!(wears_only(&plain, "#4691c3") && !wears_plumage(&plain, &PLUMAGES[0]));
    }
}
