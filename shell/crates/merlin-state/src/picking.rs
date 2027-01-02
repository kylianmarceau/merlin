//! Picking several rows of a list. A press takes one or lets it go, and a
//! stroke from there does the same to every row it crosses. Shift reaches
//! from the row pressed last, and everything can be taken at once.

use std::collections::HashSet;

/// Rows picked, by key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picking {
    picked: HashSet<String>,
    /// The row pressed last, where a reach starts.
    last: Option<String>,
    stroke: Option<Stroke>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stroke {
    from: String,
    /// It takes rows, or lets them go: what it did to the first one.
    takes: bool,
    before: HashSet<String>,
}

/// The rows from `a` to `b`, whichever comes first.
fn between<'a>(rows: &'a [String], a: &str, b: &str) -> &'a [String] {
    let place = |key: &str| rows.iter().position(|row| row == key);
    match (place(a), place(b)) {
        (Some(a), Some(b)) => &rows[a.min(b)..=a.max(b)],
        (None, Some(only)) | (Some(only), None) => &rows[only..=only],
        (None, None) => &[],
    }
}

impl Picking {
    pub fn has(&self, row: &str) -> bool {
        self.picked.contains(row)
    }

    pub fn len(&self) -> usize {
        self.picked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.picked.is_empty()
    }

    /// Lets them all go, and says whether there were any.
    pub fn clear(&mut self) -> bool {
        let any = !self.picked.is_empty();
        *self = Self::default();
        any
    }

    pub fn all(&mut self, rows: impl IntoIterator<Item = String>) {
        self.picked = rows.into_iter().collect();
        self.stroke = None;
    }

    /// `row` was pressed: it is taken, or let go. With `reach` everything
    /// from the row pressed last up to it is taken instead. A stroke can go
    /// on from there. `rows` are all of them, in order.
    pub fn press(&mut self, row: &str, reach: bool, rows: &[String]) {
        let from = self.last.clone().filter(|_| reach).unwrap_or_else(|| row.to_owned());
        let stroke = Stroke { takes: reach || !self.has(row), before: self.picked.clone(), from };
        if !reach || self.last.is_none() {
            self.last = Some(row.to_owned());
        }
        self.stroke = Some(stroke);
        self.stroke(row, rows);
    }

    /// The stroke has come to `row`. Says whether that changed anything.
    pub fn stroke(&mut self, row: &str, rows: &[String]) -> bool {
        let Some(stroke) = &self.stroke else { return false };
        let mut picked = stroke.before.clone();
        for row in between(rows, &stroke.from, row) {
            if stroke.takes {
                picked.insert(row.clone());
            } else {
                picked.remove(row);
            }
        }
        let changed = picked != self.picked;
        self.picked = picked;
        changed
    }

    /// The button is up.
    pub fn end_stroke(&mut self) {
        self.stroke = None;
    }

    /// The pointer is drawing over rows.
    pub fn stroking(&self) -> bool {
        self.stroke.is_some()
    }

    /// Only rows that are still `there` stay picked.
    pub fn keep(&mut self, there: impl Fn(&str) -> bool) {
        self.picked.retain(|row| there(row));
        self.last = self.last.take().filter(|row| there(row));
    }

    /// The rows picked, in the order of `rows`.
    pub fn in_order<'a>(&self, rows: &'a [String]) -> Vec<&'a str> {
        rows.iter().map(String::as_str).filter(|row| self.has(row)).collect()
    }
}

/// How fast a list runs along, in points a second, while something is held
/// `y` down a view `tall` high: faster the closer to an edge, within `edge`
/// of it, and not at all between.
pub fn run_along(y: f32, tall: f32, edge: f32, most: f32) -> f32 {
    let near = |distance: f32| (1.0 - distance.max(0.0) / edge).max(0.0);
    let (up, down) = (near(y), near(tall - y));
    (down * down - up * up) * most
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<String> {
        ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec()
    }

    fn picked(picking: &Picking) -> String {
        picking.in_order(&rows()).concat()
    }

    #[test]
    fn a_press_takes_a_row_and_another_lets_it_go() {
        let mut picking = Picking::default();
        picking.press("b", false, &rows());
        picking.press("d", false, &rows());
        assert_eq!(picked(&picking), "bd");
        picking.press("b", false, &rows());
        assert_eq!((picked(&picking).as_str(), picking.len()), ("d", 1));
    }

    #[test]
    fn a_stroke_does_to_the_rest_what_it_did_to_the_first() {
        let mut picking = Picking::default();
        picking.press("b", false, &rows());
        assert!(picking.stroke("d", &rows()));
        assert_eq!(picked(&picking), "bcd");
        assert!(!picking.stroke("d", &rows()), "it was there already");
        // Drawn back, it gives back what it took; past the start it takes
        // the other side.
        picking.stroke("a", &rows());
        assert_eq!(picked(&picking), "ab");
        picking.end_stroke();
        assert!(!picking.stroke("e", &rows()), "the button is up");
        // From a row that is picked it lets go.
        picking.all(rows());
        picking.press("e", false, &rows());
        picking.stroke("c", &rows());
        assert_eq!(picked(&picking), "ab");
    }

    #[test]
    fn shift_reaches_from_the_row_pressed_last() {
        let mut picking = Picking::default();
        picking.press("d", false, &rows());
        picking.press("b", true, &rows());
        assert_eq!(picked(&picking), "bcd");
        // And from there again, not from the end of the reach.
        picking.press("e", true, &rows());
        assert_eq!(picked(&picking), "bcde");
        // With nothing pressed before, only the row itself.
        let mut picking = Picking::default();
        picking.press("c", true, &rows());
        assert_eq!(picked(&picking), "c");
    }

    #[test]
    fn rows_that_have_gone_are_not_picked_any_more() {
        let mut picking = Picking::default();
        picking.all(rows());
        picking.keep(|row| row != "c");
        assert_eq!(picked(&picking), "abde");
        assert!(picking.clear() && picking.is_empty() && !picking.clear());
    }

    #[test]
    fn a_list_runs_along_near_its_edges_only() {
        assert_eq!(run_along(200.0, 400.0, 40.0, 900.0), 0.0);
        assert_eq!(run_along(41.0, 400.0, 40.0, 900.0), 0.0);
        assert_eq!(run_along(-20.0, 400.0, 40.0, 900.0), -900.0);
        let (near, at) = (run_along(380.0, 400.0, 40.0, 900.0), run_along(400.0, 400.0, 40.0, 900.0));
        assert!(near > 0.0 && near < at && at == 900.0);
    }
}
