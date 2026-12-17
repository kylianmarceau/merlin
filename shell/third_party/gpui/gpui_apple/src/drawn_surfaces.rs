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

#[derive(Default)]
pub(crate) struct DrawnSurfaces {
    /// The latest last; the last is on screen.
    drawn: Vec<IOSurfaceID>,
    volatile: Vec<CFRetained<IOSurfaceRef>>,
    /// How many surfaces the system refused to make volatile.
    refused: usize,
    /// How many surface IDs were remembered when the window last parked.
    drawn_at_park: usize,
}

impl DrawnSurfaces {
    pub(crate) fn drew(&mut self, surface: &IOSurfaceRef) {
        let id = surface.id();
        self.drawn.retain(|drawn| *drawn != id);
        if self.drawn.len() == REMEMBERED {
            self.drawn.remove(0);
        }
        self.drawn.push(id);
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
        for &id in &self.drawn {
            if id == on_screen {
                alive.push(id);
                continue;
            }
            let Some(surface) = IOSurfaceRef::lookup(id) else {
                continue;
            };
            alive.push(id);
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
