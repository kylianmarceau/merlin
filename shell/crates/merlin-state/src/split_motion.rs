//! A split opening beside a page and closing again. The page that stays
//! makes room, and the other slides in from its own edge at the size it
//! will have, so only one page is laid out again on the way.

/// How far in from an edge of the page area: a share of its length and
/// some points, so it holds at any window size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Inset {
    pub share: f64,
    pub points: f64,
}

/// One side's place along the split: in from its start, and from its end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    pub start: Inset,
    pub end: Inset,
}

/// Both sides, the first taking `ratio` of what the gap leaves, `open` of
/// the way (0 to 1) from the `stay` side having it all.
pub fn sides(ratio: f64, gap: f64, stay: usize, open: f64) -> [Side; 2] {
    // As `tab_drag::pane_rects` shares it.
    let shares = [ratio.clamp(0.1, 0.9), (1.0 - ratio).clamp(0.1, 0.9)];
    let sum = shares[0] + shares[1];
    let (kept, other) = if stay == 0 { (shares[0] / sum, shares[1] / sum) } else { (shares[1] / sum, shares[0] / sum) };
    let shut = 1.0 - open;
    // What the other side takes with the gap: `other` of the rest, and the gap.
    let staying = Side { start: Inset::default(), end: Inset { share: other * open, points: gap * kept * open } };
    let coming = Side {
        start: Inset { share: kept + other * shut, points: gap * (other + kept * shut) },
        end: Inset { share: -other * shut, points: -gap * kept * shut },
    };
    let turned = |side: Side| Side { start: side.end, end: side.start };
    if stay == 0 { [staying, coming] } else { [turned(coming), turned(staying)] }
}

/// Both sides as a hand moves what is between them, the first having
/// `share`. One with less than `least` is on its way out: it keeps the size
/// it has there, so its page isn't laid out again, and goes over its own edge.
pub fn divided(share: f64, least: f64, gap: f64, stay: usize, open: f64) -> [Side; 2] {
    let shares = [share, 1.0 - share];
    match shares.iter().position(|left| *left < least) {
        Some(going) if open >= 1.0 || stay != going => {
            let ratio = if going == 0 { least } else { 1.0 - least };
            sides(ratio, gap, 1 - going, shares[going].max(0.0) / least * open)
        }
        _ => sides(share, gap, stay, open),
    }
}

/// The middle of the gap between both sides, in from the start.
pub fn between([first, second]: [Side; 2]) -> Inset {
    Inset { share: (1.0 - first.end.share + second.start.share) / 2.0, points: (second.start.points - first.end.points) / 2.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(side: Side, length: f64) -> (f64, f64) {
        let from = |inset: Inset| inset.share * length + inset.points;
        (from(side.start), length - from(side.end))
    }

    fn near(a: (f64, f64), b: (f64, f64)) {
        assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9, "{a:?} is not {b:?}");
    }

    #[test]
    fn a_side_that_gets_too_small_keeps_its_size_and_goes_over_its_edge() {
        let divided = |share, open| divided(share, 0.22, 6.0, 1, open).map(|side| at(side, 1006.0));
        let middle = |share: f64| {
            let middle = between(super::divided(share, 0.22, 6.0, 1, 1.0));
            middle.share * 1006.0 + middle.points
        };
        assert_eq!(divided(0.3, 1.0), sides(0.3, 6.0, 0, 1.0).map(|side| at(side, 1006.0)));
        assert!((middle(0.3) - 303.0).abs() < 1e-9);
        // 220 points wide at the least, and a hand that goes on takes it out.
        for share in [0.219, 0.15, 0.05, 0.0] {
            let [going, staying] = divided(share, 1.0);
            assert!((going.1 - going.0 - 220.0).abs() < 1e-9, "{going:?}");
            assert!((going.1 - share * 1000.0).abs() < 6.5 && staying.0 >= going.1, "{going:?} {staying:?}");
            assert!((staying.1 - 1006.0).abs() < 1e-9);
            assert!(middle(share) >= going.1 && middle(share) <= staying.0);
        }
        near(divided(0.0, 1.0)[1], (0.0, 1006.0));
        // Let go there, it goes on from where it is.
        for (held, left) in divided(0.15, 1.0).iter().zip(divided(0.15, 0.999_999)) {
            assert!((held.0 - left.0).abs() < 0.01 && (held.1 - left.1).abs() < 0.01, "{held:?} {left:?}");
        }
        near(divided(0.15, 0.0)[1], (0.0, 1006.0));
        // The other side does the same at its own edge.
        let [staying, going] = super::divided(0.9, 0.22, 6.0, 0, 1.0).map(|side| at(side, 1006.0));
        assert!((going.1 - going.0 - 220.0).abs() < 1e-9 && going.1 > 1006.0 && staying.0 == 0.0);
    }

    #[test]
    fn the_page_that_stays_makes_room_and_the_other_slides_in() {
        // 1006 long with a gap of 6: the sides have 250 and 750.
        let open = sides(0.25, 6.0, 0, 1.0);
        near(at(open[0], 1006.0), (0.0, 250.0));
        near(at(open[1], 1006.0), (256.0, 1006.0));
        assert_eq!(sides(0.25, 6.0, 1, 1.0).map(|s| at(s, 1006.0)), open.map(|s| at(s, 1006.0)));

        let shut = sides(0.25, 6.0, 0, 0.0);
        near(at(shut[0], 1006.0), (0.0, 1006.0));
        near(at(shut[1], 1006.0), (1012.0, 1762.0));
        let shut = sides(0.25, 6.0, 1, 0.0);
        near(at(shut[1], 1006.0), (0.0, 1006.0));
        near(at(shut[0], 1006.0), (-256.0, -6.0));

        // Halfway, the gap between them holds and the coming side has its size.
        for stay in [0, 1] {
            let half = sides(0.25, 6.0, stay, 0.5).map(|s| at(s, 1006.0));
            assert!((half[1].0 - half[0].1 - 6.0).abs() < 1e-9, "{half:?}");
            let coming = half[1 - stay];
            assert!((coming.1 - coming.0 - [250.0, 750.0][1 - stay]).abs() < 1e-9);
        }
    }
}
