//! A link's preview growing out of the link and folding back into it. The
//! card keeps its shape sideways, so its page is never laid out again on the
//! way: it is drawn smaller, and opens downwards as it grows.

use crate::geometry::Rect;

/// How the card is laid out and scaled about its centre at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Growth {
    pub rect: Rect,
    pub scale: f64,
    pub opacity: f64,
}

/// How soon the card is solid: by a fifth of the way.
const SOLID: f64 = 5.0;

/// The card on its way from `link` to `card`, `t` from 0 to 1.
pub fn growth(link: &Rect, card: &Rect, t: f64) -> Growth {
    let between = |from: f64, to: f64| from + (to - from) * t;
    let scale = between(link.width / card.width.max(1.0), 1.0);
    // Laid out this tall, it shows as tall as it has opened.
    let height = between(link.height, card.height) / scale;
    let corner = (between(link.x, card.x), between(link.y, card.y));
    let rect = Rect {
        x: corner.0 - card.width * (1.0 - scale) / 2.0,
        y: corner.1 - height * (1.0 - scale) / 2.0,
        width: card.width,
        height,
    };
    Growth { rect, scale, opacity: (t * SOLID).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What shows of a card laid out and scaled like this.
    fn shown(g: &Growth) -> (f64, f64, f64, f64) {
        let (w, h) = (g.rect.width * g.scale, g.rect.height * g.scale);
        (g.rect.x + (g.rect.width - w) / 2.0, g.rect.y + (g.rect.height - h) / 2.0, w, h)
    }

    #[test]
    fn it_starts_as_the_link_and_ends_as_the_card() {
        let link = Rect { x: 300.0, y: 200.0, width: 120.0, height: 20.0 };
        let card = Rect { x: 100.0, y: 50.0, width: 1000.0, height: 700.0 };
        let close = |a: (f64, f64, f64, f64), b: &Rect| {
            [(a.0, b.x), (a.1, b.y), (a.2, b.width), (a.3, b.height)].iter().all(|(a, b)| (a - b).abs() < 1e-9)
        };
        let start = growth(&link, &card, 0.0);
        assert!(close(shown(&start), &link), "{:?}", shown(&start));
        assert_eq!(start.opacity, 0.0);
        let end = growth(&link, &card, 1.0);
        assert_eq!((end.rect, end.scale, end.opacity), (card, 1.0, 1.0));
        let half = growth(&link, &card, 0.5);
        assert_eq!(half.rect.width, card.width, "the page is never laid out narrower");
        assert_eq!(half.opacity, 1.0);
        let (x, y, w, h) = shown(&half);
        assert!((x - 200.0).abs() < 1e-9 && (y - 125.0).abs() < 1e-9);
        assert!((w - 560.0).abs() < 1e-9 && (h - 360.0).abs() < 1e-9);
    }
}
