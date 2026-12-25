//! One site's colours melting into the next's, along the toolbar and in the
//! tab joined to it.

use std::time::Instant;

use gpui::{App, Window};
use merlin_theme::chrome::SiteChrome;
use merlin_theme::motion::{curve, duration};
use merlin_theme::{Mode, Rgba, Theme};

use crate::motion::Tween;

/// Words and icons change colour in this many steps: each is a picture of
/// its own for every icon.
const INK_STEPS: f32 = 6.0;

/// The toolbar's colours on their way from one site's to the next's.
struct Melt {
    from: (SiteChrome, Rgba),
    to: (SiteChrome, Rgba),
    mode: Mode,
    run: Tween,
}

impl Melt {
    fn now(&self, theme: &Theme) -> (SiteChrome, Rgba) {
        if !self.run.moving() {
            return self.to.clone();
        }
        let t = self.run.value() as f32;
        let ink = (t * INK_STEPS).round() / INK_STEPS;
        (self.from.0.towards(&self.to.0, t, ink, theme), self.from.1.towards(self.to.1, t))
    }

    fn step(&mut self, to: (SiteChrome, Rgba), theme: &Theme, now: Instant) -> (SiteChrome, Rgba) {
        self.run.tick(now);
        if self.mode != theme.mode || theme.reduce_motion {
            // Light and dark change the whole window at once.
            self.run = Tween::at(1.0);
        } else if self.to != to {
            self.from = self.now(theme);
            self.run = Tween::at(0.0);
            self.run.aim(1.0, duration::SPACE_COLOR, curve::MOVE);
            self.run.tick(now);
        }
        (self.to, self.mode) = (to, theme.mode);
        self.now(theme)
    }
}

/// `chrome` as the toolbar and the joined tab wear it now, and the line
/// under them: one site's colour melts into the next's, with the shell's.
pub fn use_melting(chrome: &SiteChrome, theme: &Theme, window: &mut Window, cx: &mut App) -> (SiteChrome, Rgba) {
    let to = (chrome.clone(), chrome.rule(theme));
    let state = window.use_keyed_state("site-melt", cx, |_, _| Melt {
        from: to.clone(),
        to: to.clone(),
        mode: theme.mode,
        run: Tween::at(1.0),
    });
    let (worn, moving) = state.update(cx, |melt, _| (melt.step(to, theme, Instant::now()), melt.run.moving()));
    if moving {
        window.request_animation_frame();
    }
    worn
}

#[cfg(test)]
mod tests {
    use super::*;
    use merlin_theme::Role;
    use merlin_theme::chrome::{ToolbarColor, site_chrome};
    use merlin_theme::color::contrast_ratio;
    use std::time::Duration;

    #[test]
    fn a_sites_colour_melts_but_light_and_dark_do_not() {
        let theme = Theme::default();
        let look = |hex: &str| {
            let chrome = site_chrome(theme.mode, None, ToolbarColor::Match, false, Some(hex));
            (chrome.clone(), chrome.rule(&theme))
        };
        let (red, blue) = (look("#802020"), look("#202080"));
        let start = Instant::now();
        let mut melt = Melt { from: red.clone(), to: red.clone(), mode: theme.mode, run: Tween::at(1.0) };
        assert_eq!(melt.step(red.clone(), &theme, start), red);
        melt.step(blue.clone(), &theme, start);
        let half = melt.step(blue.clone(), &theme, start + duration::SPACE_COLOR / 2);
        assert!(half.0.bar != red.0.bar && half.0.bar != blue.0.bar);
        assert_eq!(half.0.roles.len(), blue.0.roles.len());
        assert_eq!(melt.step(blue.clone(), &theme, start + Duration::from_secs(1)), blue);
        // From a dark site to a light one its icons never fade into the bar.
        let (dark, light) = (look("#123A6B"), look("#FFFFFF"));
        let mut melt = Melt { from: dark.clone(), to: dark, mode: theme.mode, run: Tween::at(1.0) };
        melt.step(light.clone(), &theme, start);
        for ms in 0..=duration::SPACE_COLOR.as_millis() as u64 {
            let (now, _) = melt.step(light.clone(), &theme, start + Duration::from_millis(ms));
            let icon = now.roles.iter().find(|(role, _)| *role == Role::IconPrimary).expect("an icon's colour").1;
            assert!(contrast_ratio(icon, now.bar) > 2.5, "{ms} ms: {icon:?} on {:?}", now.bar);
        }
        // Reduce Motion lands at once.
        let still = Theme { reduce_motion: true, ..theme.clone() };
        assert_eq!(melt.step(red.clone(), &still, start + Duration::from_secs(2)), red);
    }
}
