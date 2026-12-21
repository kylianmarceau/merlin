//! The surfaces a window has drawn into, so that parking it for idleness can
//! mark the ones it will not draw into again as volatile.
//!
//! Core Animation lets go of the old-size drawables of a parked layer, shrunk
//! to 1 by 1, only once the window server has, which on an idle window came
//! seconds or minutes later, or not before the next frame: a parked New Tab
//! window still owned three full-window drawables (42 MiB) when Gate 5 read
//! its memory. It also cycles through more surfaces than the three drawables
//! it hands out at once (six or seven before one park), so the surfaces are
//! remembered by ID, without keeping any alive, and looked up when the window
//! parks. A volatile surface does not count against the app and the system
//! may take its pages back; Chromium treats its idle buffers the same way.
//! The surface on screen is left alone: the window shows it.

use objc2_core_foundation::CFRetained;
use objc2_io_surface::{IOSurfaceID, IOSurfacePurgeabilityState, IOSurfaceRef};

/// How many surface IDs are remembered, the latest last.
const REMEMBERED: usize = 16;

#[derive(Clone, Copy)]
struct Surface {
    id: IOSurfaceID,
    presented: bool,
}

#[derive(Default)]
pub(crate) struct DrawnSurfaces {
    /// The latest last; the last is on screen.
    drawn: Vec<Surface>,
    volatile: Vec<CFRetained<IOSurfaceRef>>,
    /// How many surfaces the system refused to make volatile.
    refused: usize,
    /// How many surface IDs were remembered when the window last parked.
    drawn_at_park: usize,
}

impl DrawnSurfaces {
    pub(crate) fn drew(&mut self, surface: &IOSurfaceRef) {
        self.remember(surface.id(), true);
    }

    pub(crate) fn skipped(&mut self, surface: &IOSurfaceRef) {
        self.remember(surface.id(), false);
    }

    fn remember(&mut self, id: IOSurfaceID, presented: bool) {
        if presented {
            self.drawn.retain(|drawn| drawn.id != id);
        } else if self.drawn.is_empty() || self.drawn.iter().any(|drawn| drawn.id == id) {
            return;
        }
        if self.drawn.len() == REMEMBERED {
            self.drawn.remove(0);
        }
        // A display link can deliver one more drawable after the last
        // present. An unused drawable must never displace the screen.
        let index = self.drawn.len() - usize::from(!presented);
        self.drawn.insert(index, Surface { id, presented });
    }

    /// Marks every surface the window drew into that is still alive, but the
    /// one on screen, volatile, keeping them until [`Self::restore`] so that
    /// none is drawn into while it may be purged.
    ///
    /// The IDs outlive the park: a window parks and wakes several times on
    /// its way to rest, and a surface it last drew into before an earlier
    /// park can still be alive at this one.
    pub(crate) fn park(&mut self) {
        self.drawn_at_park = self.drawn.len();
        let Some(&on_screen) = self.drawn.last() else {
            return;
        };
        let mut alive = Vec::with_capacity(self.drawn.len());
        for &entry in &self.drawn {
            let id = entry.id;
            if id == on_screen.id {
                alive.push(entry);
                continue;
            }
            let Some(surface) = IOSurfaceRef::lookup(id) else {
                continue;
            };
            alive.push(entry);
            if !entry.presented && surface.is_in_use() {
                continue;
            }
            if self.volatile.iter().any(|held| held.id() == id) {
                continue;
            }
            if !set(&surface, IOSurfacePurgeabilityState::PurgeableVolatile) {
                self.refused += 1;
            }
            self.volatile.push(surface);
        }
        self.drawn = alive;
    }

    /// Makes the volatile surfaces ordinary again and lets go of them.
    pub(crate) fn restore(&mut self) {
        for surface in self.volatile.drain(..) {
            set(&surface, IOSurfacePurgeabilityState::PurgeableNonVolatile);
        }
    }

    pub(crate) fn volatile(&self) -> usize {
        self.volatile.len()
    }

    pub(crate) fn refused(&self) -> usize {
        self.refused
    }

    pub(crate) fn drawn_at_park(&self) -> usize {
        self.drawn_at_park
    }
}

impl Drop for DrawnSurfaces {
    fn drop(&mut self) {
        self.restore();
    }
}

fn set(surface: &IOSurfaceRef, state: IOSurfacePurgeabilityState) -> bool {
    // SAFETY: A null `old_state` is allowed, and the surface is alive.
    let result = unsafe { surface.set_purgeable(state.bits(), std::ptr::null_mut()) };
    if result != 0 {
        log::debug!("IOSurfaceSetPurgeable({}) returned {result}", state.bits());
    }
    result == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unused_frames_never_replace_the_last_drawn_frame() {
        let mut surfaces = DrawnSurfaces::default();
        surfaces.remember(1, false);
        assert!(surfaces.drawn.is_empty());
        surfaces.remember(2, true);
        for id in 1..=64 {
            surfaces.remember(id, false);
            surfaces.remember(id, false);
            assert_eq!(surfaces.drawn.last().unwrap().id, 2);
            assert!(surfaces.drawn.last().unwrap().presented);
        }
        assert_eq!(surfaces.drawn.len(), REMEMBERED);
        assert_eq!(surfaces.drawn.iter().filter(|s| s.id == 64).count(), 1);
        surfaces.remember(64, true);
        assert_eq!(surfaces.drawn.len(), REMEMBERED);
        assert_eq!(surfaces.drawn.last().unwrap().id, 64);
        assert!(surfaces.drawn.last().unwrap().presented);
    }
}
