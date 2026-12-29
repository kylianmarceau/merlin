//! Merlin's interface, drawn by GPUI.

/// `Debug` for an element whose handlers can't be printed: its name and
/// the listed fields.
macro_rules! debug_fields {
    ($ty:ident { $($field:ident),* $(,)? }) => {
        impl std::fmt::Debug for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($ty))
                    $(.field(stringify!($field), &self.$field))*
                    .finish_non_exhaustive()
            }
        }
    };
}

pub mod address_panel;
pub mod artwork;
pub mod blend_picture;
pub mod bloom;
pub mod button;
pub mod colour_mix;
pub mod colour_wheel;
pub mod controls;
pub mod dismiss;
pub mod editing;
pub mod enter_choice;
pub mod fade;
pub mod favicon;
pub mod feedback;
pub mod field;
pub mod field_light;
pub mod fold;
pub mod gallery;
pub mod gesture;
pub mod glyph;
pub mod highlight;
pub mod icon;
mod image_cache;
pub mod leaving;
pub mod melt;
pub mod menu;
pub mod motion;
pub mod nudges;
pub mod overlay;
pub mod page_hints;
pub mod painted_tulip;
pub mod pins;
pub mod popover;
pub mod press;
pub mod reorder;
pub mod roll;
pub mod rows;
pub mod rule;
pub mod scroll_calm;
pub mod shell_wash;
pub mod sidebar;
pub mod stir;
pub mod strip_motion;
pub mod style;
pub mod surface;
pub mod tab_switcher;
pub mod tabs_motion;
pub mod tiles;
pub mod tooltip;
pub mod tulip;
pub mod worn;
pub mod zoom;
