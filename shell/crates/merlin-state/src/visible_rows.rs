//! Which of a long list's rows are drawn: those in view, with some to
//! spare above and below, and in place of each run of the rest a single
//! space of their height, so the list keeps its length and the scroll bar
//! its place. The sidebar's tabs stay smooth with hundreds of them.

/// One slot of the list as drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot<T> {
    /// A row to draw.
    Row(T),
    /// A space standing in for rows out of view.
    Space(f32),
}

/// Coalesce hidden rows as they arrive. Each pair carries the row to draw
/// and its height. Keep any row crossing the band, plus e.g. a dragged row.
/// Return the end of the list in the same coordinates as the band.
pub fn visible_rows<T>(
    rows: impl IntoIterator<Item = (T, f32)>,
    gap: f32,
    start: f32,
    band: (f32, f32),
    keep: impl Fn(&T) -> bool,
) -> (Vec<Slot<T>>, f32) {
    let mut slots = Vec::new();
    // Rows waiting to be one space: their total height and how many.
    let mut hidden = (0.0, 0usize);
    let mut y = start;
    let flush = |slots: &mut Vec<Slot<T>>, hidden: &mut (f32, usize)| {
        if hidden.1 > 0 {
            // The rows' own gaps between them go into the space; the ones
            // around it stay the list's.
            slots.push(Slot::Space(hidden.0 + gap * (hidden.1 - 1) as f32));
            *hidden = (0.0, 0);
        }
    };
    for (row, height) in rows {
        let shown = y + height >= band.0 && y <= band.1;
        if shown || keep(&row) {
            flush(&mut slots, &mut hidden);
            slots.push(Slot::Row(row));
        } else {
            hidden.0 += height;
            hidden.1 += 1;
        }
        y += height + gap;
    }
    flush(&mut slots, &mut hidden);
    let end = if slots.is_empty() { start } else { y - gap };
    (slots, end)
}

/// The part of a list to draw: what shows of it, scrolled by `offset`
/// in a view `height` tall, and as much again above and below.
pub fn band(offset: f32, height: f32) -> (f32, f32) {
    (offset - height, offset + height * 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_index(
        heights: &[f32],
        gap: f32,
        start: f32,
        band: (f32, f32),
        keep: impl Fn(usize) -> bool,
    ) -> (Vec<Slot<usize>>, f32) {
        visible_rows(heights.iter().copied().enumerate(), gap, start, band, |i| keep(*i))
    }

    #[test]
    fn grouped_rows_can_borrow_their_contents() {
        let rows = ["a", "bc", "d"];
        let (slots, end) =
            visible_rows(rows.iter().map(|row| (*row, row.len() as f32 * 10.0)), 2.0, 6.0, (19.0, 20.0), |_| false);
        assert_eq!(slots, vec![Slot::Space(10.0), Slot::Row("bc"), Slot::Space(10.0)]);
        assert_eq!(end, 50.0);
    }

    fn total(slots: &[Slot<usize>], heights: &[f32], gap: f32) -> f32 {
        let sizes: Vec<f32> = slots
            .iter()
            .map(|slot| match slot {
                Slot::Row(i) => heights[*i],
                Slot::Space(h) => *h,
            })
            .collect();
        sizes.iter().sum::<f32>() + gap * (sizes.len().saturating_sub(1)) as f32
    }

    #[test]
    fn rows_out_of_view_become_one_space_each_side_of_the_same_length() {
        let heights = vec![10.0; 100];
        let (slots, end) = by_index(&heights, 2.0, 0.0, (240.0, 300.0), |_| false);
        // Rows 20 to 25 cross 240..300 (each row takes 12).
        assert_eq!(slots.first(), Some(&Slot::Space(20.0 * 10.0 + 19.0 * 2.0)));
        let rows: Vec<usize> = slots.iter().filter_map(|s| if let Slot::Row(i) = s { Some(*i) } else { None }).collect();
        assert_eq!(rows, (20..=25).collect::<Vec<_>>());
        assert!(matches!(slots.last(), Some(Slot::Space(_))));
        assert_eq!(slots.len(), 8);
        // Drawn this way the list is exactly as long as with every row.
        assert_eq!(total(&slots, &heights, 2.0), end);
        assert_eq!(end, 100.0 * 10.0 + 99.0 * 2.0);
    }

    #[test]
    fn kept_rows_are_drawn_wherever_they_are() {
        let heights = vec![10.0, 30.0, 10.0, 10.0, 10.0];
        let (slots, end) = by_index(&heights, 0.0, 0.0, (0.0, 5.0), |i| i == 3);
        assert_eq!(slots, vec![Slot::Row(0), Slot::Space(40.0), Slot::Row(3), Slot::Space(10.0)]);
        assert_eq!(total(&slots, &heights, 0.0), end);
    }

    #[test]
    fn a_short_list_is_drawn_whole() {
        let (slots, end) = by_index(&[8.0, 8.0], 1.0, 4.0, band(0.0, 400.0), |_| false);
        assert_eq!(slots, vec![Slot::Row(0), Slot::Row(1)]);
        assert_eq!(end, 21.0);
        assert_eq!(by_index(&[], 1.0, 4.0, (0.0, 1.0), |_| false), (vec![], 4.0));
    }

    #[test]
    fn the_band_spares_a_view_above_and_below() {
        assert_eq!(band(500.0, 200.0), (300.0, 900.0));
    }
}
