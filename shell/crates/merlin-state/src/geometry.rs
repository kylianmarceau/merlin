//! Places in a window, in points from its top-left corner.

/// `Rect`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Whether (x, y) is inside, edges included.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }

    /// Whether the two share any area.
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

/// Places by tab ID, in order.
pub type Panes = Vec<(String, Rect)>;

/// The place of `id` among `panes`.
pub fn pane<'a>(panes: &'a Panes, id: &str) -> Option<&'a Rect> {
    panes.iter().find(|(pane, _)| pane == id).map(|(_, rect)| rect)
}
