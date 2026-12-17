//! Finder's icon for a kind of file (`fileIcon` in the React shell), for
//! the downloads panel.

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_app_kit::NSImage;
use objc2_foundation::NSString;

use crate::symbols::{SymbolBitmap, draw_image};

/// Draws Finder's icon for files ending in `extension` (no dot; empty for
/// a plain document), `points` square at `scale` pixels per point.
pub fn render_file_icon(extension: &str, points: f64, scale: f64) -> Option<SymbolBitmap> {
    let scale = scale.clamp(1.0, 4.0);
    let side = (points.clamp(8.0, 256.0) * scale).ceil() as usize;
    autoreleasepool(|_| {
        // SAFETY: `sharedWorkspace` takes no arguments and returns the
        // process's workspace, which lives as long as the process.
        let workspace: *mut AnyObject = unsafe { msg_send![class!(NSWorkspace), sharedWorkspace] };
        let kind = NSString::from_str(extension);
        // SAFETY: `iconForFileType:` takes an NSString and returns an
        // autoreleased NSImage (never nil), retained here before the pool drains.
        let image: Option<Retained<NSImage>> = unsafe { msg_send![workspace, iconForFileType: &*kind] };
        let image = image?;
        let pixels = draw_image(&image, side, side, None)?;
        Some(SymbolBitmap { width: side as u32, height: side as u32, scale: scale as f32, bgra: pixels })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_document_icon() {
        let bitmap = render_file_icon("pdf", 32.0, 2.0).expect("an icon");
        assert_eq!((bitmap.width, bitmap.height), (64, 64));
        assert!(bitmap.bgra.as_chunks::<4>().0.iter().any(|p| p[3] == 255), "some of it is opaque");
    }
}
