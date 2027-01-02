//! The Merlin executable.
//!
//! Chromium owns the process: `main` (in `merlin-abi`, a port of the React
//! Native host's `main.m`) loads its framework and calls `ChromeMain`, and
//! Chromium asks this executable for each browser window's interface through
//! `MerlinShellGetAPI`. GPUI draws the interface, attached to Chromium's run
//! loop.

#![no_main]

mod actions;
mod address;
mod address_field;
mod app_icon;
mod arc_spaces;
mod bookmarks_bar;
mod browser_window;
mod chrome;
mod colour_panel;
mod compact;
mod copied;
mod corner;
mod downloads;
mod drop_overlay;
mod engine;
mod extensions;
mod favourites;
mod find_bar;
mod footer;
mod gpui_app;
mod hints;
mod host;
mod hover_card;
mod joy;
mod lands;
mod library;
mod link_pill;
mod link_rules;
mod list_motion;
mod look;
mod media_player;
mod model;
mod naming;
mod new_tab_popup;
mod note;
mod notices;
mod nudges;
mod onboarding;
mod onboarding_choices;
mod onboarding_import;
mod own_blocking;
mod page_area;
mod page_controls;
mod palette;
mod pinned;
mod pinned_links;
mod platform;
mod prefs;
mod prompt;
mod rail;
mod recovery;
mod resize_edge;
mod restyle;
mod row_drag;
mod search_field;
mod settings;
mod settings_fields;
mod settings_panes;
mod shell_tint;
mod sidebar;
mod sidebar_bookmarks;
mod slide;
mod space_colours;
mod spaces;
mod start_page;
mod status_line;
mod strip;
mod strip_drag;
mod suggestions;
mod swipe_arrow;
mod tab_cycle;
mod tab_menu;
mod tab_switcher;
mod tile_drag;
mod toolbar;
mod trace;
mod translate;
mod translate_pill;
mod translate_settings;
mod translator;
mod updates;
mod webkit;
mod zoom_pill;

merlin_abi::shell_main!(host::Shell::new());
