//! What a page has taken of the Mac, and when the window says so: the whole
//! screen, the pointer or the keyboard. It is said each time the browser asks
//! for it, for a few seconds, and again when the pointer goes to the top.

use std::time::{Duration, Instant};

use merlin_protocol::Access;
use merlin_protocol::vocabulary::AccessKind;

use crate::format::left_to_right;

/// The most letters of a site that are written. The end of it says whose it
/// is, so a longer one loses its start.
const MOST: usize = 44;

/// What is said of an access: whose it is, what they have, and the key that
/// takes it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub site: String,
    pub has: &'static str,
    /// The key has to be held.
    pub hold: bool,
    pub key: &'static str,
}

impl Words {
    pub fn of(access: &Access) -> Self {
        let site = match (access.kind, access.site.as_str()) {
            (AccessKind::Extension, _) => "An extension".to_owned(),
            (_, "") => "This page".to_owned(),
            (_, site) => left_to_right(&ending(site)),
        };
        let has = match access.kind {
            AccessKind::Fullscreen | AccessKind::Keyboard => "is full screen",
            AccessKind::FullscreenPointer => "is full screen and has your pointer",
            AccessKind::Pointer => "has your pointer",
            AccessKind::Extension => "made this full screen",
        };
        let key = if access.kind == AccessKind::Extension { "⌃⌘F" } else { "esc" };
        Self { site, has, hold: access.kind == AccessKind::Keyboard, key }
    }

    /// All of it, for VoiceOver.
    pub fn spoken(&self, download: bool) -> String {
        let leave = match (self.hold, self.key) {
            (true, _) => "Hold Escape to leave.",
            (false, "esc") => "Press Escape to leave.",
            (false, _) => "Press Control Command F to leave.",
        };
        let download = if download { "A download has started. " } else { "" };
        format!("{download}{} {}. {leave}", self.site, self.has)
    }
}

/// Whether the page at `url` is the site, so its icon may stand for it. A
/// page inside another page can have the screen too.
pub fn is_page(url: &str, site: &str) -> bool {
    crate::engines::site_of(url).is_some_and(|origin| origin == site || origin.strip_prefix("https://") == Some(site))
}

/// The end of a long site.
fn ending(site: &str) -> String {
    let over = site.chars().count().saturating_sub(MOST);
    if over == 0 { site.to_owned() } else { format!("…{}", site.chars().skip(over + 1).collect::<String>()) }
}

/// How long each part of it takes (`merlin_theme::motion::telling::dropped`).
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub comes: Duration,
    pub waits: Duration,
    pub stays: Duration,
    pub lingers: Duration,
}

/// When a window says what its page has.
#[derive(Debug, Default)]
pub struct Telling {
    /// The time it was last told to say it.
    times: Option<f64>,
    /// It has yet to come: since when it waits for the screen to be the
    /// page's, and when it is.
    waits: Option<Instant>,
    from: Option<Instant>,
    until: Option<Instant>,
}

impl Telling {
    /// The page has this now, and the window is `settled` in full screen or
    /// needs none.
    pub fn follow(&mut self, access: Option<&Access>, settled: bool, times: Times, now: Instant) {
        let Some(access) = access else {
            *self = Self::default();
            return;
        };
        if self.times != Some(access.times) {
            self.times = Some(access.times);
            (self.waits, self.from, self.until) = (Some(now), None, None);
        }
        if let Some(since) = self.waits
            && (settled || now.duration_since(since) >= times.waits)
        {
            let from = now + times.comes;
            (self.waits, self.from, self.until) = (None, Some(from), Some(from + times.stays));
        }
    }

    /// The pointer moved, `near` the top edge or not.
    pub fn moved(&mut self, near: bool, times: Times, now: Instant) {
        if self.times.is_none() || self.waits.is_some() {
            return;
        }
        let shows = self.shows(now);
        if near && !shows && self.from.is_none_or(|from| from <= now) {
            self.from = Some(now);
        }
        if near || shows {
            let stays = now + if near { times.stays } else { times.lingers };
            self.until = Some(self.until.map_or(stays, |until| until.max(stays)));
        }
    }

    pub fn shows(&self, now: Instant) -> bool {
        self.from.is_some_and(|from| from <= now) && self.until.is_some_and(|until| now < until)
    }

    /// When it next comes or goes, by itself.
    pub fn next(&self, times: Times, now: Instant) -> Option<Instant> {
        [self.waits.map(|since| since + times.waits), self.from, self.until].into_iter().flatten().filter(|at| *at > now).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMES: Times = Times {
        comes: Duration::from_millis(260),
        waits: Duration::from_millis(1500),
        stays: Duration::from_millis(4000),
        lingers: Duration::from_millis(1500),
    };

    fn access(kind: AccessKind, site: &str, times: f64) -> Access {
        Access { kind, site: site.into(), download: false, times }
    }

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn it_names_who_has_what_and_the_way_out() {
        let words =
            |kind, site| Words::of(&access(kind, site, 1.0)).spoken(false).replace(['\u{2066}', '\u{2069}', '\u{200e}'], "");
        assert_eq!(words(AccessKind::Fullscreen, "tidewater.film"), "tidewater.film is full screen. Press Escape to leave.");
        assert_eq!(words(AccessKind::Keyboard, "play.example"), "play.example is full screen. Hold Escape to leave.");
        assert_eq!(words(AccessKind::Pointer, ""), "This page has your pointer. Press Escape to leave.");
        assert_eq!(words(AccessKind::Extension, "x"), "An extension made this full screen. Press Control Command F to leave.");
        assert!(Words::of(&access(AccessKind::Fullscreen, "a.b", 1.0)).spoken(true).starts_with("A download has started. "));
    }

    #[test]
    fn a_page_has_its_icon_only_for_itself() {
        assert!(is_page("https://tidewater.film/keeper?at=3", "tidewater.film"));
        assert!(is_page("http://tidewater.film/", "http://tidewater.film"));
        assert!(!is_page("https://tidewater.film/", "http://tidewater.film"));
        assert!(!is_page("https://blog.test/a", "tidewater.film"), "a film in someone else's page");
        assert!(!is_page("about:blank", ""));
    }

    #[test]
    fn a_long_site_keeps_its_end() {
        let long = format!("{}.bank.example.evil.test", "login".repeat(20));
        let short = ending(&long);
        assert_eq!(short.chars().count(), MOST);
        assert!(short.starts_with('…') && short.ends_with(".bank.example.evil.test"));
        assert_eq!(ending("tidewater.film"), "tidewater.film");
    }

    #[test]
    fn it_comes_once_the_screen_is_the_pages_and_goes_after_a_while() {
        let (mut telling, start) = (Telling::default(), Instant::now());
        let film = access(AccessKind::Fullscreen, "tidewater.film", 1.0);
        telling.follow(Some(&film), false, TIMES, start);
        assert!(!telling.shows(start + ms(900)), "the Mac is still at it");
        telling.follow(Some(&film), true, TIMES, start + ms(700));
        assert!(!telling.shows(start + ms(900)));
        assert!(telling.shows(start + ms(960)) && telling.shows(start + ms(4900)));
        assert!(!telling.shows(start + ms(4960)));
        assert_eq!(telling.next(TIMES, start + ms(1000)), Some(start + ms(4960)));
        // Told again, it says it again.
        telling.follow(Some(&access(AccessKind::Fullscreen, "tidewater.film", 2.0)), true, TIMES, start + ms(9000));
        assert!(telling.shows(start + ms(9300)));
        telling.follow(None, true, TIMES, start + ms(9400));
        assert!(!telling.shows(start + ms(9400)));
    }

    #[test]
    fn it_is_said_even_when_the_mac_never_gives_the_screen() {
        let (mut telling, start) = (Telling::default(), Instant::now());
        let film = access(AccessKind::Fullscreen, "tidewater.film", 1.0);
        telling.follow(Some(&film), false, TIMES, start);
        assert_eq!(telling.next(TIMES, start), Some(start + ms(1500)));
        telling.follow(Some(&film), false, TIMES, start + ms(1500));
        assert!(telling.shows(start + ms(1760)));
    }

    #[test]
    fn a_pointer_keeps_it_and_the_top_edge_brings_it_back() {
        let (mut telling, start) = (Telling::default(), Instant::now());
        telling.follow(Some(&access(AccessKind::Fullscreen, "a.test", 1.0)), true, TIMES, start);
        telling.moved(false, TIMES, start + ms(4000));
        assert!(telling.shows(start + ms(5400)) && !telling.shows(start + ms(5500)));
        telling.moved(false, TIMES, start + ms(8000));
        assert!(!telling.shows(start + ms(8000)), "elsewhere it stays away");
        telling.moved(true, TIMES, start + ms(9000));
        assert!(telling.shows(start + ms(9000)) && telling.shows(start + ms(12_900)));
        // Without a page that has anything there is nothing to say.
        let mut none = Telling::default();
        none.moved(true, TIMES, start);
        assert!(!none.shows(start));
    }
}
