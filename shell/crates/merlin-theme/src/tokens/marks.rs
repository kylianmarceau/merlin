//! Small drawn marks, on a square 16 units across unless they say otherwise.

/// A point on the square.
pub type At = (f32, f32);

/// A petal's outline from its foot and back, as two curves each way: where
/// each goes, and the two points that bend it. The slim one bursts from a
/// bookmark, about its middle; the full one is thrown, and turns about its
/// foot.
pub const SLIM: [(At, At, At); 4] = [
    ((2.6, 8.4), (2.6, 3.0), (3.4, 5.6)),
    ((0.0, 11.5), (2.0, 10.0), (1.0, 11.0)),
    ((-2.6, 8.4), (-1.0, 11.0), (-2.0, 10.0)),
    ((0.0, 1.0), (-3.4, 5.6), (-2.6, 3.0)),
];
pub const SLIM_FOOT: At = (0.0, 1.0);
pub const SLIM_MIDDLE: f32 = 6.0;
pub const FULL: [(At, At, At); 2] = [((0.0, -11.7), (4.7, -2.9), (6.1, -7.3)), ((0.0, -0.7), (-6.1, -7.3), (-4.7, -2.9))];
pub const FULL_FOOT: At = (0.0, -0.7);
pub const FULL_MIDDLE: f32 = -6.0;

/// The burst of a bookmark: its ring, and where its petals start and end.
pub const BURST_RING: f32 = 14.5;
pub const BURST_PETALS: usize = 7;
pub const BURST_FROM: f32 = 9.0;
pub const BURST_FAR: (f32, f32) = (22.0, 17.0);

/// The two sheets of copying: the one behind, whose two open ends the front
/// one covers, and the front one. Their line, and the round of their corners.
pub const SHEET_BEHIND: (f32, f32, f32) = (2.5, 10.7, 5.3);
pub const SHEET_FRONT: (f32, f32) = (5.3, 13.5);
pub const SHEET_LINE: f32 = 1.3;
pub const SHEET_CORNER: f32 = 2.0;

/// Play's two halves, corner by corner, and the bars of pause they become.
pub const PLAY: [[At; 4]; 2] =
    [[(3.6, 2.2), (8.3, 5.1), (8.3, 10.9), (3.6, 13.8)], [(8.1, 5.0), (13.2, 8.0), (13.2, 8.0), (8.1, 11.0)]];
pub const PAUSE: [[At; 4]; 2] =
    [[(3.4, 2.6), (6.7, 2.6), (6.7, 13.4), (3.4, 13.4)], [(9.3, 2.6), (12.6, 2.6), (12.6, 13.4), (9.3, 13.4)]];
pub const PLAY_LINE: f32 = 1.1;

/// The seal of a big moment, on a square 24 units across: its waves, how far
/// out they go and come back in (each rounded on its way), and its tick.
pub const SEAL_UNITS: f32 = 24.0;
pub const SEAL_WAVES: usize = 12;
pub const SEAL_OUT: f32 = 11.6;
pub const SEAL_IN: f32 = 8.5;
pub const SEAL_TICK: f32 = 15.6;

/// The light over glass tiles: how near the pointer has to be to a tile, how
/// far its light reaches along an edge, how wide the lit edge is, and the
/// pieces the edge is lit in.
pub const TORCH_NEAR: f32 = 74.0;
pub const TORCH_EDGE: f32 = 62.0;
pub const TORCH_LINE: f32 = 1.0;
pub const TORCH_PIECE: f32 = 4.0;
/// How strong it is on the edge and inside, dark and light.
pub const TORCH_DARK: (f32, f32) = (0.78, 0.1);
pub const TORCH_LIGHT: (f32, f32) = (1.0, 0.34);
/// The picture of the light: its side in pixels.
pub const TORCH_PICTURE: u32 = 128;
