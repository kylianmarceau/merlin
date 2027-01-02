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

pub mod act;
pub mod address_panel;
pub mod artwork;
pub mod aside;
pub mod asking;
pub mod blend_picture;
pub mod bloom;
pub mod button;
pub mod carry;
mod clip;
pub mod colour_mix;
pub mod colour_wheel;
pub mod controls;
pub mod dismiss;
pub mod divider;
pub mod dropped;
pub mod editing;
pub mod enlarge;
pub mod enter_choice;
pub mod fade;
pub mod fan;
pub mod favicon;
pub mod feedback;
pub mod feel;
pub mod field;
pub mod field_light;
pub mod fold;
pub mod foot_bar;
pub mod gallery;
pub mod gesture;
pub mod give;
pub mod glide;
pub mod glyph;
pub mod highlight;
pub mod hold;
pub mod hop;
pub mod icon;
mod image_cache;
pub mod keys;
pub mod lands;
pub mod lean;
pub mod leaving;
pub mod melt;
pub mod menu;
pub mod mistake;
pub mod motion;
pub mod nudges;
pub mod overlay;
pub mod page_hints;
pub mod painted_tulip;
pub mod petals;
pub mod picking;
pub mod pile;
pub mod pins;
pub mod play;
pub mod pop_up;
pub mod popover;
pub mod pour;
pub mod press;
pub mod progress;
pub mod reach;
pub mod reorder;
pub mod results;
pub mod roll;
pub mod row_drag;
pub mod rows;
pub mod rule;
pub mod ruler;
pub mod scenery;
pub mod scroll_calm;
pub mod scrub;
pub mod seal;
pub mod secret;
pub mod shell_wash;
pub mod showcase;
pub mod sidebar;
pub mod skeleton;
pub mod slider;
pub mod spread;
pub mod stepper;
pub mod stir;
pub mod strip_motion;
pub mod style;
pub mod surface;
pub mod swipe_off;
pub mod tab_switcher;
pub mod tabs_motion;
pub mod tiles;
pub mod tooltip;
pub mod torch;
pub mod tulip;
pub mod waiting;
pub mod walk;
pub mod worn;
pub mod zoom;
