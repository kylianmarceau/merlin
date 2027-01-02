//! What the pill at the end of the tabs along the top tells: that a file is
//! on its way, that it has come, and that a page sees or hears. Each is told
//! once, for a moment; the newest takes the place of what was told before.

use std::collections::HashMap;
use std::sync::Arc;

use merlin_protocol::vocabulary::TabCapture;
use merlin_protocol::{Download, DownloadState, Tab};

use crate::format::download_status;

/// How long each stays, in milliseconds.
const ARRIVING: u64 = 2300;
const ARRIVED: u64 = 3400;
const USING: u64 = 2400;
const OFF: u64 = 1300;
/// It goes this soon after the pointer leaves, when its time was up before.
const AFTER: u64 = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// A download, by its ID.
    Arriving(String),
    Arrived(String),
    /// A tab's page is using the camera or the microphone.
    Using {
        tab: String,
        what: TabCapture,
    },
    Off(TabCapture),
}

/// What a page that uses it is said to do, and what is said once it stopped.
pub fn capture_says(what: TabCapture) -> &'static str {
    match what {
        TabCapture::Camera => "sees you",
        TabCapture::Microphone => "hears you",
        TabCapture::Both => "sees and hears you",
    }
}

pub fn capture_off(what: TabCapture) -> &'static str {
    match what {
        TabCapture::Camera => "Camera off",
        TabCapture::Microphone => "Microphone off",
        TabCapture::Both => "Camera and microphone off",
    }
}

#[derive(Clone, Debug, Default)]
pub struct Corner {
    told: Option<(u64, Told)>,
    count: u64,
    /// When it goes, in milliseconds.
    ends: Option<u64>,
    /// The pointer is on it, and its time was up meanwhile.
    over: bool,
    due: bool,
    /// The downloads known of, and whether each was still arriving.
    downloads: Option<HashMap<String, bool>>,
    /// Those whose file is in the air on its way here, and when it lands.
    landing: Vec<(String, u64)>,
    /// The tabs using the camera or the microphone, the newest last.
    using: Vec<(String, TabCapture)>,
    came: u64,
}

impl Corner {
    /// What is told, with a number that tells one telling from the next.
    pub fn told(&self) -> Option<&(u64, Told)> {
        self.told.as_ref()
    }

    /// The tab that began to use the camera or the microphone last.
    pub fn using(&self) -> Option<&(String, TabCapture)> {
        self.using.last()
    }

    /// How often a file has been told of.
    pub fn came(&self) -> u64 {
        self.came
    }

    fn tell(&mut self, told: Told, stays: u64, now: u64) {
        self.count += 1;
        self.came += u64::from(matches!(told, Told::Arriving(_) | Told::Arrived(_)));
        self.told = Some((self.count, told));
        (self.ends, self.due) = (Some(now + stays), false);
    }

    fn fold(&mut self) {
        (self.told, self.ends, self.due) = (None, None, false);
    }

    /// Takes in what changed: the downloads, and the tabs of every Space. A
    /// new download's file takes `flight` to get here.
    pub fn follow(&mut self, downloads: &[Arc<Download>], tabs: &[Arc<Tab>], flight: u64, now: u64) {
        self.follow_downloads(downloads, flight, now);
        let using: Vec<(String, TabCapture)> = tabs.iter().filter_map(|tab| Some((tab.id.clone(), tab.capture?))).collect();
        if let Some((_, Told::Using { tab, .. })) = &self.told
            && !using.iter().any(|(id, _)| id == tab)
        {
            self.fold();
        }
        self.using.retain(|(id, _)| using.iter().any(|(now, _)| now == id));
        for (tab, what) in using {
            match self.using.iter_mut().find(|(id, _)| *id == tab) {
                Some((_, known)) if *known == what => continue,
                Some((_, known)) => *known = what,
                None => self.using.push((tab.clone(), what)),
            }
            self.tell(Told::Using { tab, what }, USING, now);
        }
    }

    fn follow_downloads(&mut self, downloads: &[Arc<Download>], flight: u64, now: u64) {
        let all = || downloads.iter().map(|d| (d, d.state == DownloadState::Progress));
        let Some(known) = &mut self.downloads else {
            // A window opened again says nothing of what came before.
            self.downloads = Some(all().map(|(d, arriving)| (d.id.clone(), arriving)).collect());
            return;
        };
        let mut came = None;
        for (download, arriving) in all() {
            match known.insert(download.id.clone(), arriving) {
                None if arriving => self.landing.push((download.id.clone(), now + flight)),
                Some(true) if !arriving && !self.landing.iter().any(|(id, _)| *id == download.id) => {
                    came = (download_status(download) == "done").then(|| download.id.clone());
                }
                _ => {}
            }
        }
        known.retain(|id, _| downloads.iter().any(|d| d.id == *id));
        if let Some((_, Told::Arriving(id) | Told::Arrived(id))) = &self.told
            && (!known.contains_key(id) || (known.get(id) == Some(&false) && matches!(self.told, Some((_, Told::Arriving(_))))))
        {
            // Cancelled, or it failed: nothing more to say of it here.
            self.fold();
        }
        if let Some(id) = came {
            self.tell(Told::Arrived(id), ARRIVED, now);
        }
    }

    /// Tells what has landed, and lets go what has been told long enough.
    /// Returns how long until it is to be asked again.
    pub fn tick(&mut self, downloads: &[Arc<Download>], now: u64) -> Option<u64> {
        let landed: Vec<(String, u64)> = self.landing.extract_if(.., |(_, at)| *at <= now).collect();
        for (id, _) in landed {
            let Some(download) = downloads.iter().find(|d| d.id == id) else { continue };
            match download.state {
                DownloadState::Progress => self.tell(Told::Arriving(id), ARRIVING, now),
                // A small one is here before its picture is.
                _ if download_status(download) == "done" => self.tell(Told::Arrived(id), ARRIVED, now),
                _ => {}
            }
        }
        if self.ends.is_some_and(|ends| ends <= now) {
            self.ends = None;
            if self.over {
                self.due = true;
            } else {
                self.fold();
            }
        }
        let next = self.landing.iter().map(|(_, at)| *at).chain(self.ends).min()?;
        Some(next.saturating_sub(now))
    }

    /// The pointer is on it, or has left.
    pub fn hold(&mut self, over: bool, now: u64) {
        self.over = over;
        if !over && std::mem::take(&mut self.due) {
            self.ends = Some(now + AFTER);
        }
    }

    /// Says again who is using the camera or the microphone.
    pub fn say_using(&mut self, now: u64) {
        if let Some((tab, what)) = self.using.last().cloned()
            && !matches!(self.told, Some((_, Told::Using { .. })))
        {
            self.tell(Told::Using { tab, what }, USING, now);
        }
    }

    /// It was turned off from here. It goes even under the pointer.
    pub fn turned_off(&mut self, tab: &str, now: u64) {
        let Some(at) = self.using.iter().position(|(id, _)| id == tab) else { return };
        let (_, what) = self.using.remove(at);
        self.tell(Told::Off(what), OFF, now);
        self.over = false;
    }

    /// What it told was acted on: it goes at once.
    pub fn done(&mut self) {
        self.over = false;
        self.fold();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    const FLIGHT: u64 = 880;

    fn download(id: &str, state: DownloadState) -> Arc<Download> {
        Arc::new(Download {
            id: id.into(),
            name: format!("{id}.pdf"),
            received: 1.0,
            total: 2.0,
            state,
            status: None,
            detail: None,
            url: None,
            path: None,
        })
    }

    /// A window's downloads, and its tabs with what they are using.
    struct Window(Vec<Arc<Download>>, Vec<Arc<Tab>>);

    fn window(downloads: Vec<Arc<Download>>, using: &[(&str, TabCapture)]) -> Window {
        let tab = |id: &str| {
            let capture = using.iter().find(|(of, _)| *of == id).map(|(_, what)| *what);
            Arc::new(Tab { capture, ..testing::tab(id) })
        };
        Window(downloads, vec![tab("1"), tab("2")])
    }

    fn follow(corner: &mut Corner, window: &Window, now: u64) {
        corner.follow(&window.0, &window.1, FLIGHT, now);
    }

    fn told(corner: &Corner) -> Option<Told> {
        corner.told().map(|(_, told)| told.clone())
    }

    #[test]
    fn a_download_is_told_of_as_its_file_lands_and_again_once_it_is_here() {
        let mut corner = Corner::default();
        let before = window(vec![download("old", DownloadState::Complete)], &[]);
        follow(&mut corner, &before, 0);
        assert_eq!(corner.tick(&before.0, 0), None);
        let arriving = window(vec![download("map", DownloadState::Progress), download("old", DownloadState::Complete)], &[]);
        follow(&mut corner, &arriving, 100);
        assert_eq!((corner.tick(&arriving.0, 100), told(&corner)), (Some(FLIGHT), None));
        assert_eq!(corner.tick(&arriving.0, 980), Some(ARRIVING));
        assert_eq!(told(&corner), Some(Told::Arriving("map".into())));
        assert_eq!((corner.tick(&arriving.0, 980 + ARRIVING), told(&corner)), (None, None));
        let here = window(vec![download("map", DownloadState::Complete), download("old", DownloadState::Complete)], &[]);
        follow(&mut corner, &here, 5000);
        assert_eq!(told(&corner), Some(Told::Arrived("map".into())));
        assert_eq!(corner.tick(&here.0, 5000), Some(ARRIVED));
    }

    #[test]
    fn one_that_is_here_before_its_picture_lands_is_told_of_once() {
        let mut corner = Corner::default();
        follow(&mut corner, &window(vec![], &[]), 0);
        follow(&mut corner, &window(vec![download("map", DownloadState::Progress)], &[]), 0);
        let here = window(vec![download("map", DownloadState::Complete)], &[]);
        follow(&mut corner, &here, 200);
        assert_eq!(told(&corner), None, "it is still in the air");
        corner.tick(&here.0, FLIGHT);
        assert_eq!(told(&corner), Some(Told::Arrived("map".into())));
    }

    #[test]
    fn a_cancelled_one_is_told_of_no_more() {
        let mut corner = Corner::default();
        follow(&mut corner, &window(vec![], &[]), 0);
        let arriving = window(vec![download("map", DownloadState::Progress)], &[]);
        follow(&mut corner, &arriving, 0);
        corner.tick(&arriving.0, FLIGHT);
        follow(&mut corner, &window(vec![download("map", DownloadState::Cancelled)], &[]), 1000);
        assert_eq!(told(&corner), None);
    }

    #[test]
    fn the_pointer_keeps_it_open() {
        let mut corner = Corner::default();
        let seen = window(vec![], &[("1", TabCapture::Camera)]);
        follow(&mut corner, &seen, 0);
        corner.hold(true, 1000);
        assert_eq!(corner.tick(&seen.0, USING), None);
        assert!(corner.told().is_some());
        corner.hold(false, 9000);
        assert_eq!(corner.tick(&seen.0, 9000), Some(AFTER));
        corner.tick(&seen.0, 9000 + AFTER);
        assert_eq!(told(&corner), None);
        assert_eq!(corner.using(), Some(&("1".to_owned(), TabCapture::Camera)), "a small sign of it stays");
    }

    #[test]
    fn a_page_that_sees_is_told_of_until_it_stops() {
        let mut corner = Corner::default();
        let hears = window(vec![], &[("1", TabCapture::Microphone)]);
        follow(&mut corner, &hears, 0);
        follow(&mut corner, &hears, 10);
        assert_eq!(corner.told().map(|(count, _)| *count), Some(1), "once");
        let both = window(vec![], &[("1", TabCapture::Both)]);
        follow(&mut corner, &both, 20);
        assert_eq!(told(&corner), Some(Told::Using { tab: "1".into(), what: TabCapture::Both }));
        corner.turned_off("1", 30);
        assert_eq!((told(&corner), corner.using()), (Some(Told::Off(TabCapture::Both)), None));
        follow(&mut corner, &window(vec![], &[]), 40);
        assert_eq!(told(&corner), Some(Told::Off(TabCapture::Both)));
        // One that stops by itself takes what was told of it along.
        follow(&mut corner, &hears, 50);
        follow(&mut corner, &window(vec![], &[]), 60);
        assert_eq!((told(&corner), corner.using()), (None, None));
    }
}
