//! The colours of the toolbar and the joined tab (`tabs/siteChrome.ts`): by
//! default the colour along the top of the active page, so the toolbar runs
//! on into it, or the site's brand colour (Settings). Matching a new tab
//! uses the design's own background.

use merlin_protocol::Tab;
use merlin_state::ShellPrefs;
use merlin_state::format::is_start_url;
use merlin_state::prefs::ToolbarColor as Style;
use merlin_theme::chrome::{SiteChrome, ToolbarColor, site_chrome};
use merlin_theme::{Role, Theme};

fn toolbar_color(style: Style) -> ToolbarColor {
    match style {
        Style::Match => ToolbarColor::Match,
        Style::Soft => ToolbarColor::Soft,
        Style::Vivid => ToolbarColor::Vivid,
        Style::Workspace => ToolbarColor::Workspace,
        Style::White => ToolbarColor::White,
    }
}

/// The active tab's chrome in `theme`.
pub fn site_chrome_for(tab: Option<&Tab>, prefs: &ShellPrefs, theme: &Theme) -> SiteChrome {
    if prefs.toolbar_color == Style::Workspace {
        // The space's colour, once spaces show (3.2); the accent until then.
        let workspace = theme.colors.get(Role::Accent).to_hex();
        return site_chrome(theme.mode, Some(&workspace), ToolbarColor::Soft, false, None);
    }
    if prefs.toolbar_color == Style::Match && tab.is_some_and(crate::start_page::on_start_page) {
        let surface = crate::start_page::palette(prefs.new_tab_design, theme.mode).surface;
        return site_chrome(theme.mode, None, ToolbarColor::Match, prefs.shell_follows_site, Some(surface));
    }
    let page = tab.filter(|t| t.crashed != Some(true) && t.start != Some(true) && !is_start_url(Some(&t.url)));
    site_chrome(
        theme.mode,
        page.and_then(|t| t.color.as_deref()),
        toolbar_color(prefs.toolbar_color),
        prefs.shell_follows_site,
        page.and_then(|t| t.surface.as_deref()),
    )
}
