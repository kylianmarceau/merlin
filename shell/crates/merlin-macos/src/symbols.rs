//! SF Symbols, drawn into bitmaps GPUI shows as images: the React shell's
//! `MerlinSymbolView`. Symbols are native vector assets; the shell gives
//! their colour and size from its tokens.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSColor, NSCompositingOperation, NSFontWeight, NSFontWeightBold, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSGraphicsContext, NSImage,
    NSImageSymbolConfiguration, NSRectFillUsingOperation,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGImageAlphaInfo, CGImageByteOrderInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

/// A symbol's stroke weight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SymbolWeight {
    Regular,
    #[default]
    Medium,
    Semibold,
    Bold,
}

impl SymbolWeight {
    fn font_weight(self) -> NSFontWeight {
        // SAFETY: AppKit's font weight constants are immutable statics.
        unsafe {
            match self {
                Self::Regular => NSFontWeightRegular,
                Self::Medium => NSFontWeightMedium,
                Self::Semibold => NSFontWeightSemibold,
                Self::Bold => NSFontWeightBold,
            }
        }
    }
}

/// A drawn symbol: `width * height` pixels in BGRA order with straight
/// (not premultiplied) alpha, the layout GPUI's images use.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolBitmap {
    pub width: u32,
    pub height: u32,
    /// Pixels per point it was drawn at.
    pub scale: f32,
    pub bgra: Vec<u8>,
}

/// The sizes a symbol may be drawn at, in points, as in the React shell.
pub const POINT_SIZES: std::ops::RangeInclusive<f64> = 8.0..=64.0;

/// Draws the SF Symbol `name` at `point_size` points (clamped to
/// [`POINT_SIZES`]), in the sRGB colour `rgba` (each channel 0 to 1), at
/// `scale` pixels per point. `None` if macOS has no such symbol.
pub fn render_symbol(
    name: &str,
    point_size: f64,
    weight: SymbolWeight,
    rgba: [f64; 4],
    scale: f64,
) -> Option<SymbolBitmap> {
    let point_size = point_size.clamp(*POINT_SIZES.start(), *POINT_SIZES.end());
    let scale = scale.clamp(1.0, 4.0);
    autoreleasepool(|_| {
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(name),
            None,
        )?;
        let config =
            NSImageSymbolConfiguration::configurationWithPointSize_weight(point_size, weight.font_weight());
        let image = image.imageWithSymbolConfiguration(&config)?;
        let size: NSSize = image.size();
        let width = (size.width * scale).ceil().max(1.0) as usize;
        let height = (size.height * scale).ceil().max(1.0) as usize;
        let mut pixels = vec![0u8; width * height * 4];

        // SAFETY: kCGColorSpaceSRGB is an immutable CFString static.
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
        let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
        // SAFETY: `pixels` holds `height` rows of `width * 4` bytes and
        // outlives the context, which is dropped at the end of this closure
        // before `pixels` is read.
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                Some(&space),
                info,
            )
        }?;
        let graphics = NSGraphicsContext::graphicsContextWithCGContext_flipped(&context, false);
        let previous = NSGraphicsContext::currentContext();
        NSGraphicsContext::setCurrentContext(Some(&graphics));
        let rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(width as f64, height as f64),
        );
        image.drawInRect(rect);
        // The symbol is a template: colour it by filling over its own alpha.
        NSColor::colorWithSRGBRed_green_blue_alpha(rgba[0], rgba[1], rgba[2], rgba[3]).set();
        NSRectFillUsingOperation(rect, NSCompositingOperation::SourceAtop);
        graphics.flushGraphics();
        NSGraphicsContext::setCurrentContext(previous.as_deref());
        drop(graphics);
        drop(context);

        unpremultiply(&mut pixels);
        Some(SymbolBitmap {
            width: width as u32,
            height: height as u32,
            scale: scale as f32,
            bgra: pixels,
        })
    })
}

/// Premultiplied BGRA to straight BGRA.
fn unpremultiply(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha))
                    .min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_symbol_in_its_colour() {
        let bitmap = render_symbol("xmark", 16.0, SymbolWeight::Medium, [1.0, 0.0, 0.0, 1.0], 2.0)
            .expect("xmark exists");
        assert!(bitmap.width >= 16 && bitmap.height >= 16, "{bitmap:?}");
        let opaque: Vec<_> = bitmap.bgra.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).collect();
        assert!(!opaque.is_empty());
        // Opaque pixels are red (BGRA).
        assert!(opaque.iter().all(|p| p[2] > 200 && p[1] < 40 && p[0] < 40), "{:?}", opaque[0]);
    }

    #[test]
    fn an_unknown_symbol_draws_nothing() {
        assert!(render_symbol("no.such.symbol.merlin", 16.0, SymbolWeight::Regular, [0.0; 4], 2.0).is_none());
    }

    #[test]
    fn unpremultiplies() {
        let mut pixels = [64, 0, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0];
        unpremultiply(&mut pixels);
        assert_eq!(pixels, [128, 0, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0]);
    }
}
