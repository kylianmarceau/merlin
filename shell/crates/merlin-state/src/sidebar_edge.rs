//! The sidebar's resize edge (`ResizeEdge` in `tabs/Sidebar.tsx`): near
//! the default width it snaps there, past the limits it gives less and
//! less, and the trackpad ticks once as it reaches either.

use crate::prefs::SIDEBAR_WIDTH;

/// Where a dragged edge is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgePlace {
    #[default]
    In,
    /// Past the narrowest or widest width.
    Limit,
    /// Snapped to the default width.
    Default,
}

/// The tick an edge makes as it reaches a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeTick {
    /// A limit, felt as a level.
    Level,
    /// The default width, felt as an alignment.
    Alignment,
}

/// Where the pointer would put the edge, `raw` wide, within `snap` of the default.
pub fn edge_place(raw: f64, snap: f64) -> EdgePlace {
    let (min, max, default) = SIDEBAR_WIDTH;
    if (raw - default).abs() <= snap {
        EdgePlace::Default
    } else if raw < min || raw > max {
        EdgePlace::Limit
    } else {
        EdgePlace::In
    }
}

/// The tick for moving from `before` to `now`, once as it gets there.
pub fn edge_tick(before: EdgePlace, now: EdgePlace) -> Option<EdgeTick> {
    match now {
        _ if now == before => None,
        EdgePlace::In => None,
        EdgePlace::Limit => Some(EdgeTick::Level),
        EdgePlace::Default => Some(EdgeTick::Alignment),
    }
}

/// The width a let-go edge settles at: within the limits, whole points.
pub fn settled_width(width: f64) -> f64 {
    let (min, max, _) = SIDEBAR_WIDTH;
    width.clamp(min, max).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_snaps_to_the_default_and_ticks_once_at_each_place() {
        assert_eq!(edge_place(SIDEBAR_WIDTH.2 + 3.0, 4.0), EdgePlace::Default);
        assert_eq!(edge_place(SIDEBAR_WIDTH.0 - 1.0, 4.0), EdgePlace::Limit);
        assert_eq!(edge_place(250.0, 4.0), EdgePlace::In);
        assert_eq!(edge_tick(EdgePlace::In, EdgePlace::Limit), Some(EdgeTick::Level));
        assert_eq!(edge_tick(EdgePlace::Limit, EdgePlace::Limit), None);
        assert_eq!(edge_tick(EdgePlace::In, EdgePlace::Default), Some(EdgeTick::Alignment));
        assert_eq!(edge_tick(EdgePlace::Default, EdgePlace::In), None);
        assert_eq!(settled_width(500.4), SIDEBAR_WIDTH.1);
        assert_eq!(settled_width(212.6), 213.0);
    }
}
