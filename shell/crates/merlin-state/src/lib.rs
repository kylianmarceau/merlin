//! The shell's own state, in plain Rust: what Chromium's snapshots don't
//! say and the shell decides for itself. No GPUI here, so every rule is
//! tested without a window. Chromium stays the authority on browser state;
//! nothing here is kept in its place.

pub mod access;
pub mod app_icons;
pub mod arc_spaces;
pub mod block_rules;
pub mod bookmarks;
pub mod clear_data;
pub mod compact_search;
pub mod corner;
pub mod drags;
pub mod edge_tabs;
pub mod engines;
pub mod favicon;
pub mod favourite_folders;
pub mod favourite_grid;
pub mod format;
pub mod geometry;
pub mod glass;
pub mod hot_key;
pub mod hover;
pub mod library;
pub mod link_drop;
pub mod link_rules;
pub mod list_motion;
pub mod media_player;
pub mod naming;
pub mod note;
pub mod omnibox;
pub mod onboarding;
pub mod page_controls;
pub mod peek_motion;
pub mod picking;
pub mod pinned;
pub mod prefs;
pub mod private_site_prefs;
pub mod prompts;
pub mod quitting;
pub mod recovery;
pub mod row_order;
pub mod security;
pub mod settings;
pub mod sidebar_edge;
pub mod sign_in;
pub mod site_look;
pub mod space_colour;
pub mod space_manager;
pub mod space_menu;
pub mod spaces;
pub mod split_motion;
pub mod splits;
pub mod status_line;
pub mod store;
pub mod strip_layout;
pub mod surfaces;
pub mod tab_cycle;
pub mod tab_drag;
pub mod tab_groups;
pub mod tab_looks;
pub mod tab_menu;
pub mod translation;
pub mod unread;
pub mod updates;
pub mod visible_rows;
pub mod webkit_model;
pub mod workspace_theme;

#[cfg(test)]
pub(crate) mod testing;

pub use geometry::Rect;
pub use prefs::{PreferenceStore, ShellPrefs};
pub use store::{BrowserState, BrowserStore, Effect, Panel, PopoverName};
