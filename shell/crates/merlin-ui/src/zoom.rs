//! When a page's size has changed by hand, so its new one shows for a moment.

use std::time::Instant;

use merlin_state::format::display_host;
use merlin_theme::motion::duration;

/// The size of the page showing.
#[derive(Debug, Default)]
pub struct Watched {
    /// The tab and its site: another's size is not a change of size.
    page: (String, String),
    came: Option<Instant>,
    pub percent: f64,
    /// Changes so far, and whether the last one still shows.
    pub changes: u64,
    pub shows: bool,
    pub hovered: bool,
}

impl Watched {
    pub fn see(&mut self, tab: &str, url: &str, percent: f64, now: Instant) {
        let page = (tab.to_owned(), display_host(url));
        if self.page != page {
            *self = Self { page, came: Some(now), percent, changes: self.changes, ..Self::default() };
        } else if self.percent != percent {
            self.percent = percent;
            if self.came.is_none_or(|came| now.duration_since(came) >= duration::ZOOM_SETTLE) {
                self.changes += 1;
                self.shows = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn only_a_change_of_the_same_sites_size_shows() {
        let (mut watched, start) = (Watched::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        watched.see("1", "https://a.example/", 100.0, start);
        // Its site's own size, as the page is still coming in.
        watched.see("1", "https://a.example/", 125.0, at(100));
        assert!(!watched.shows);
        watched.see("1", "https://a.example/next", 150.0, at(5000));
        assert!(watched.shows && watched.changes == 1);
        watched.see("1", "https://b.example/", 100.0, at(6000));
        assert!(!watched.shows);
        watched.see("2", "https://b.example/", 80.0, at(9000));
        assert!(!watched.shows && watched.changes == 1);
    }
}
