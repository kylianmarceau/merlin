//! The colours of the toolbar and the joined tab (`tabs/siteChrome.ts`): by
//! default the colour along the top of the active page, so the toolbar runs
//! on into it, or the site's brand colour (Settings). Over a new tab it is
//! the page's own: `PageColours`, where that shows the window's.

use gpui::{Background, Bounds, IntoElement, Pixels, Styled, Window, canvas, fill, linear_color_stop, linear_gradient};
use merlin_protocol::Tab;
use merlin_state::ShellPrefs;
use merlin_state::format::is_start_url;
use merlin_state::prefs::ToolbarColor as Style;
use merlin_theme::blend::Blend;
use merlin_theme::chrome::{SiteChrome, ToolbarColor, field_tint, site_chrome, workspace_chrome};
use merlin_theme::tokens::new_tab::veiled;
use merlin_theme::{Mode, Rgba, Theme};
use merlin_ui::style::{Radius, color, pt};
use merlin_ui::worn::Dress;

fn toolbar_color(style: Style) -> ToolbarColor {
    match style {
        Style::Match => ToolbarColor::Match,
        Style::Soft => ToolbarColor::Soft,
        Style::Vivid => ToolbarColor::Vivid,
        Style::Workspace => ToolbarColor::Workspace,
        Style::White => ToolbarColor::White,
    }
}

/// The colours of a new tab page as the toolbar over it and the tab joined
/// to that show them, so that all three are one sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageColours {
    pub blend: Blend,
    pub mode: Mode,
    /// How far they have come over the toolbar's own, 0 to 1.
    pub shown: f32,
}

impl PageColours {
    /// `bar`, the toolbar's own, under them from one end of `bounds` to the
    /// other, along its foot.
    pub fn along(&self, bar: Rgba, bounds: Bounds<Pixels>, window: &Window) -> Background {
        self.between(bar, bounds, window, |colour| colour)
    }

    fn between(&self, bar: Rgba, bounds: Bounds<Pixels>, window: &Window, shade: fn(Rgba) -> Rgba) -> Background {
        let whole = window.viewport_size();
        let y = bounds.bottom() / whole.height;
        let at = |x: Pixels| color(shade(bar.towards(veiled(self.blend.at(x / whole.width, y), self.mode), self.shown)));
        linear_gradient(90.0, linear_color_stop(at(bounds.left()), 0.0), linear_color_stop(at(bounds.right()), 1.0))
    }
}

/// What the toolbar's address field is on, for its tint under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldGround {
    /// The toolbar's own colour.
    pub bar: Rgba,
    /// The new tab page's, over it.
    pub page: Option<PageColours>,
}

impl FieldGround {
    /// The tint, `strength` of the way in, filling its parent.
    pub fn tint(self, strength: f32, radius: Radius) -> impl IntoElement + Styled {
        let Self { bar, page } = self;
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let tint = match page {
                    Some(page) => page.between(bar, bounds, window, field_tint),
                    None => color(field_tint(bar)).into(),
                };
                let corner = pt(radius.value()).min(bounds.size.height / 2.0);
                window.paint_quad(fill(bounds, tint.opacity(strength)).corner_radii(corner));
            },
        )
    }
}

/// Whether the toolbar over `tab` is part of its new tab page.
pub fn on_page_sheet(tab: Option<&Tab>, prefs: &ShellPrefs) -> bool {
    prefs.toolbar_color == Style::Match && tab.is_some_and(crate::start_page::on_start_page)
}

/// The active tab's chrome in `theme`. `dress` is what a new tab page wears.
pub fn site_chrome_for(
    tab: Option<&Tab>,
    prefs: &ShellPrefs,
    theme: &Theme,
    space_colour: Option<&str>,
    dress: &Dress,
) -> SiteChrome {
    if prefs.toolbar_color == Style::Workspace {
        return workspace_chrome(theme, space_colour);
    }
    if on_page_sheet(tab, prefs) {
        let surface = crate::start_page::surface(prefs.new_tab_design, theme.mode, dress).to_hex();
        // The page is already in the window's colours, which stay its own.
        return site_chrome(theme.mode, None, ToolbarColor::Match, false, Some(&surface));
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
