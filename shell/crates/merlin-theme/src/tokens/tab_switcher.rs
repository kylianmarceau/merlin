//! Control-Tab's panel: the address panel's sheet with every open tab in it,
//! as cards five to a row or as rows one under the other.

/// Between two cards or two rows, and between two columns of rows.
pub const GAP: f32 = 4.0;
pub const COLUMN_GAP: f32 = 8.0;
/// A page's picture is this much as tall as it is wide.
pub const SHAPE: f32 = 0.625;

/// A card: its picture with its icon and title under it.
pub mod card {
    pub const PER_ROW: usize = 5;
    /// How wide a picture is, and what share of that it keeps before the
    /// panel takes more of the window's height.
    pub const PICTURE: f32 = 160.0;
    pub const SHRINKS: f32 = 0.8;
    /// With more tabs pictures get flatter, down to `FLAT`; then rows get
    /// longer while pictures are `NARROW` wide; then flatter again to `LEAST`.
    pub const FLAT: f32 = 40.0;
    pub const NARROW: f32 = 56.0;
    pub const LEAST: f32 = 24.0;
    /// Rows get shorter rather than have pictures narrower than this.
    pub const COMFORTABLE: f32 = 72.0;
    /// Round the picture, under the title, and between the two.
    pub const INSET: f32 = 8.0;
    pub const FOOT: f32 = 6.0;
    pub const TITLE_GAP: f32 = 6.0;
    /// The most of the window the panel takes: its width, then its height
    /// at first and at last.
    pub const ACROSS: f32 = 0.92;
    pub const DOWN: (f32, f32) = (0.66, 0.92);
}

/// A row: its picture, its icon and its title on one line.
pub mod row {
    /// How tall it is, down to the address panel's own as tabs are added.
    pub const HEIGHT: f32 = 54.0;
    /// How wide, and the least before the last columns are left out.
    pub const WIDTH: f32 = 360.0;
    pub const NARROW: f32 = 160.0;
    /// Above, below and before the picture.
    pub const INSET: f32 = 6.0;
    pub const PICTURE_GAP: f32 = 12.0;
    pub const TITLE_GAP: f32 = 9.0;
    pub const END: f32 = 14.0;
    pub const ACROSS: f32 = 0.94;
    pub const DOWN: f32 = 0.84;
}
