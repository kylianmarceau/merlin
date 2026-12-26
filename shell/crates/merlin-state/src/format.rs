//! Plain formatting helpers (`lib/format.ts`). No GPUI, no browser state.
//! Dates and times in the reader's locale come from the platform
//! (`merlin-macos`); this only decides which words a day gets.

use merlin_protocol::{Download, DownloadState};

/// How a day reads in a list: relative when recent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    Today,
    Yesterday,
    /// Neither: the platform writes the date out.
    Date,
}

/// Which day `ms` falls on relative to `now_ms`, both in the reader's local
/// time (milliseconds since the epoch plus the local UTC offset).
pub fn day(local_ms: f64, local_now_ms: f64) -> Day {
    const DAY: f64 = 86_400_000.0;
    let (day, today) = ((local_ms / DAY).floor(), (local_now_ms / DAY).floor());
    if day == today {
        Day::Today
    } else if day == today - 1.0 {
        Day::Yesterday
    } else {
        Day::Date
    }
}

/// The host a person recognises: "example.com" for "https://www.example.com/a".
/// For lists and labels that say nothing about security (history,
/// suggestions, a tab without a title). The address field and site badges
/// use the tab's `display_url`, `display_host` and `security`, which
/// Chromium computes.
pub fn display_host(url: &str) -> String {
    let Some(authority) = authority(url) else { return url.to_owned() };
    // A user name and password, up to the authority's last "@", are never
    // shown: they let "https://accounts.example@evil.test" pass for accounts.example.
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = host.strip_prefix("www.").unwrap_or(host);
    strip_port(host).to_owned()
}

/// The authority of `scheme://authority/…`, if `url` has one.
fn authority(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    (valid && end > 0).then(|| &rest[..end])
}

fn strip_port(host: &str) -> &str {
    match host.rsplit_once(':') {
        Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    }
}

/// The site and the rest of an address shown without its scheme; one that
/// has none (`mailto:`) is all rest.
pub fn split_address(address: &str) -> (&str, &str) {
    let end = address.find(['/', '?', '#']).unwrap_or(address.len());
    let (host, rest) = address.split_at(end);
    match host.split_once(':') {
        Some((_, port)) if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) => ("", address),
        _ => (host, rest),
    }
}

/// The address as the field shows it while not editing, when the engine
/// sent no `display_url`.
pub fn display_address(url: &str) -> String {
    if url.is_empty() || url == "about:blank" {
        return String::new();
    }
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let scheme = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        0
    };
    let mut rest = &url[scheme..];
    if scheme > 0 {
        // The user name and password, up to the authority's last "@".
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        if let Some(at) = rest[..end].rfind('@') {
            rest = &rest[at + 1..];
        }
    }
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    rest.strip_suffix('/').unwrap_or(rest).to_owned()
}

/// The address field's resting text: the site, then the rest of the address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressParts {
    pub host: String,
    pub rest: String,
}

/// Splits the address field's resting text, preferring Chromium's
/// formatting (`display_url`, `display_host`) when the engine sent it.
pub fn address_parts(url: &str, display_url: Option<&str>, display_host_: Option<&str>) -> AddressParts {
    let shown = display_url.map_or_else(|| display_address(url), str::to_owned);
    let host = match display_url {
        Some(_) => display_host_.unwrap_or_default().to_owned(),
        None => display_host(url),
    };
    if !host.is_empty() && shown.starts_with(&host) {
        AddressParts { rest: shown[host.len()..].to_owned(), host }
    } else {
        AddressParts { host: shown, rest: String::new() }
    }
}

/// Text that must read left to right, as an address does: a host in Hebrew
/// or Arabic would otherwise turn the whole line right to left. A
/// left-to-right mark first sets the line's direction.
pub fn left_to_right(text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("\u{200E}{text}") }
}

/// Percent done, or `None` without a total.
pub fn percent(received: f64, total: f64) -> Option<u32> {
    (total > 0.0).then(|| (received / total * 100.0).round().min(100.0) as u32)
}

/// How far along downloads arriving together are, 0 to 1: their bytes so
/// far over their total. `None` while any of them has no known size yet.
pub fn overall_progress(downloads: &[(f64, f64)]) -> Option<f64> {
    if downloads.is_empty() || downloads.iter().any(|&(_, total)| total.is_nan() || total <= 0.0) {
        return None;
    }
    let total: f64 = downloads.iter().map(|&(_, total)| total).sum();
    let received: f64 = downloads.iter().map(|&(received, total)| received.min(total)).sum();
    Some(received / total)
}

/// 1234567 as "1,234,567".
pub fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// "349 MB", as Chromium and Finder write sizes (decimal units).
pub fn format_bytes(bytes: f64) -> String {
    if bytes.is_nan() || bytes <= 0.0 {
        return String::new();
    }
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes, 0);
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} bytes", value.round())
    } else if value >= 100.0 || unit == 1 {
        format!("{} {}", value.round(), UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// A file name's extension, lower case, or "".
pub fn file_extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((_, ext)) if (1..=8).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric()) => {
            ext.to_ascii_lowercase()
        }
        _ => String::new(),
    }
}

/// What a download is doing: Chromium's own word for it (progress, paused,
/// done, failed, cancelled, removed or dangerous), or one from its state.
pub fn download_status(d: &Download) -> String {
    d.status.clone().unwrap_or_else(|| {
        match d.state {
            DownloadState::Complete => "done",
            DownloadState::Interrupted => "failed",
            DownloadState::Cancelled => "cancelled",
            DownloadState::Progress => "progress",
        }
        .to_owned()
    })
}

/// The downloads panel's second line, as in Ardia: the size of a finished
/// file, progress while it arrives, otherwise what happened. Chromium's
/// detail adds the site ("165 MB · example.com"), which the panel leaves out.
pub fn download_line(d: &Download) -> String {
    let status = download_status(d);
    let size = format_bytes(if d.total > 0.0 { d.total } else { d.received });
    let host = d.url.as_deref().map(display_host).unwrap_or_default();
    let parts: Vec<&str> =
        d.detail.as_deref().unwrap_or_default().split(" · ").filter(|part| !part.is_empty() && *part != host).collect();
    match status.as_str() {
        "done" if !size.is_empty() => size,
        "done" => parts.join(" · "),
        "removed" if !size.is_empty() => format!("{size} · Deleted"),
        "removed" => "Deleted".to_owned(),
        "cancelled" => "Cancelled".to_owned(),
        _ if !parts.is_empty() => parts.join(" · "),
        _ => size,
    }
}

fn is_internal(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["about:", "chrome:", "chrome-untrusted:", "devtools:", "merlin:"].iter().any(|scheme| lower.starts_with(scheme))
}

/// The page's own title, or "" while Chromium shows an internal address in
/// its place (the start page's, while a new tab loads its first page).
pub fn page_title(title: Option<&str>) -> &str {
    match title {
        Some(title) if !title.is_empty() && !is_internal(title) => title,
        _ => "",
    }
}

/// A page as a menu or list names it: "New Tab" for the start page, else its
/// title, else its address.
pub fn page_label(title: Option<&str>, url: Option<&str>) -> String {
    if is_start_url(url) {
        return "New Tab".to_owned();
    }
    let title = page_title(title);
    if !title.is_empty() {
        return title.to_owned();
    }
    let address = display_address(url.unwrap_or_default());
    if address.is_empty() { "Untitled".to_owned() } else { address }
}

/// A tab's name in its row, the Window menu and the tab switcher
/// (`tabTitle`): the name the person gave it, "New Tab" for the start
/// page, its page's title, else its address.
pub fn tab_title(tab: &merlin_protocol::Tab, fallback: &str) -> String {
    if let Some(name) = tab.name.as_deref().filter(|name| !name.is_empty()) {
        return name.to_owned();
    }
    let title = if is_start_url(Some(&tab.url)) { "New Tab" } else { page_title(Some(&tab.title)) };
    if !title.is_empty() {
        return title.to_owned();
    }
    let address = tab.display_url.clone().unwrap_or_else(|| display_address(&tab.url));
    if address.is_empty() { fallback.to_owned() } else { left_to_right(&address) }
}

/// New tabs show the shell's start page instead of a web page.
pub fn is_start_url(url: Option<&str>) -> bool {
    let Some(url) = url.filter(|url| !url.is_empty() && *url != "about:blank") else { return true };
    let Some(rest) = url.strip_prefix("chrome://").or_else(|| url.strip_prefix("merlin://")) else { return false };
    let page = rest.strip_suffix('/').unwrap_or(rest);
    matches!(page, "newtab" | "new-tab-page" | "merlin-start" | "start")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_numbers_are_grouped_in_threes() {
        assert_eq!([0, 999, 1000, 1_234_567].map(grouped), ["0", "999", "1,000", "1,234,567"]);
    }

    #[test]
    fn hosts_and_addresses_read_the_way_a_person_would_say_them() {
        assert_eq!(display_host("https://www.example.com:8443/a?b"), "example.com");
        assert_eq!(display_address("https://www.example.com/"), "example.com");
        assert_eq!(display_address("about:blank"), "");
    }

    #[test]
    fn new_tab_pages_are_recognised_in_every_spelling() {
        for url in ["", "about:blank", "chrome://newtab/", "merlin://start"] {
            assert!(is_start_url(Some(url)), "{url}");
        }
        assert!(is_start_url(None));
        assert!(!is_start_url(Some("https://example.com")));
    }

    #[test]
    fn an_internal_address_standing_in_for_a_title_is_no_title() {
        for title in [Some("chrome://newtab"), Some("merlin://start"), Some("about:blank"), None] {
            assert_eq!(page_title(title), "");
        }
        assert_eq!(page_title(Some("Example Domain")), "Example Domain");
        assert_eq!(page_label(Some("chrome://newtab"), Some("chrome://newtab/")), "New Tab");
        assert_eq!(page_label(Some(""), Some("https://example.com/a")), "example.com/a");
    }

    #[test]
    fn days_are_relative_when_recent() {
        let hour = 3_600_000.0;
        let now = 20_000.0 * 24.0 * hour + 12.0 * hour;
        assert_eq!(day(now, now), Day::Today);
        assert_eq!(day(now - 27.0 * hour, now), Day::Yesterday);
        assert_eq!(day(now - 40.0 * hour, now), Day::Date);
        assert_eq!(percent(5.0, 10.0), Some(50));
        assert_eq!(percent(5.0, 0.0), None);
        assert_eq!(overall_progress(&[]), None);
        assert_eq!(overall_progress(&[(25.0, 100.0), (75.0, 100.0)]), Some(0.5));
        assert_eq!(overall_progress(&[(25.0, 100.0), (3.0, 0.0)]), None);
        assert_eq!(overall_progress(&[(120.0, 100.0)]), Some(1.0));
    }

    fn download(status: &str, state: DownloadState, received: f64, total: f64, detail: &str, url: Option<&str>) -> Download {
        Download {
            id: "1".into(),
            name: "a".into(),
            received,
            total,
            state,
            status: Some(status.into()),
            detail: Some(detail.into()),
            url: url.map(Into::into),
            path: None,
        }
    }

    #[test]
    fn download_sizes_and_lines_read_as_in_the_downloads_panel() {
        assert_eq!(format_bytes(349_000_000.0), "349 MB");
        assert_eq!(format_bytes(1_500_000.0), "1.5 MB");
        assert_eq!(format_bytes(0.0), "");
        assert_eq!(file_extension("Merlin-0.2.0-beta.13-arm64.dmg"), "dmg");
        let done =
            download("done", DownloadState::Complete, 165e6, 165e6, "165 MB · github.com", Some("https://github.com/a.dmg"));
        assert_eq!(download_line(&done), "165 MB");
        assert_eq!(
            download_line(&download("cancelled", DownloadState::Cancelled, 1.0, 2.0, "Cancelled · x.com", None)),
            "Cancelled"
        );
        let progress = download("progress", DownloadState::Progress, 1.0, 2.0, "1 of 2 MB · 3 min left", None);
        assert_eq!(download_line(&progress), "1 of 2 MB · 3 min left");
    }

    #[test]
    fn a_user_name_before_at_never_passes_for_the_host() {
        assert_eq!(display_host("https://accounts.google.com@evil.test/"), "evil.test");
        assert_eq!(display_host("https://user:pa@ss@evil.test:8443/x"), "evil.test");
        assert_eq!(display_address("https://accounts.google.com@evil.test/login"), "evil.test/login");
        assert_eq!(display_address("http://a:b@www.evil.test/"), "evil.test");
        assert_eq!(display_address("https://u:p@ss@evil.test/a@b"), "evil.test/a@b");
    }

    #[test]
    fn the_address_field_prefers_chromiums_formatting() {
        let parts = |host: &str, rest: &str| AddressParts { host: host.into(), rest: rest.into() };
        assert_eq!(
            address_parts("https://accounts.google.com@evil.test:8443/a", Some("evil.test:8443/a"), Some("evil.test:8443")),
            parts("evil.test:8443", "/a")
        );
        // A spoofed host stays in punycode, as Chromium sent it.
        assert_eq!(
            address_parts("https://xn--80ak6aa92e.test/", Some("xn--80ak6aa92e.test"), Some("xn--80ak6aa92e.test")),
            parts("xn--80ak6aa92e.test", "")
        );
        // A page without a site part (merlin://version) is all host.
        assert_eq!(address_parts("chrome://version", Some("merlin://version"), Some("")), parts("merlin://version", ""));
        // An older engine: the shell's own fallback, without the user name.
        assert_eq!(address_parts("https://me@www.example.com/a", None, None), parts("example.com", "/a"));
    }

    #[test]
    fn a_tab_is_named_by_its_name_then_its_title_then_its_address() {
        let tab = |url: &str, title: &str| merlin_protocol::Tab { url: url.into(), title: title.into(), ..Default::default() };
        assert_eq!(tab_title(&tab("https://a.test/x", "A page"), "New Tab"), "A page");
        assert_eq!(tab_title(&tab("chrome://newtab/", "chrome://newtab"), "New Tab"), "New Tab");
        assert_eq!(tab_title(&tab("https://www.a.test/x", "about:blank"), "New Tab"), "\u{200E}a.test/x");
        let named = merlin_protocol::Tab { name: Some("Mail".into()), ..tab("https://a.test/", "Inbox") };
        assert_eq!(tab_title(&named, "New Tab"), "Mail");
    }

    #[test]
    fn addresses_read_left_to_right() {
        assert_eq!(left_to_right("\u{05E9}\u{05DC}\u{05D5}\u{05DD}.test/a"), "\u{200E}\u{05E9}\u{05DC}\u{05D5}\u{05DD}.test/a");
        assert_eq!(left_to_right(""), "");
    }

    #[test]
    fn an_address_splits_at_the_end_of_its_site() {
        assert_eq!(split_address("example.com/a/b?c"), ("example.com", "/a/b?c"));
        assert_eq!(split_address("example.com"), ("example.com", ""));
        assert_eq!(split_address("localhost:8080/a"), ("localhost:8080", "/a"));
        assert_eq!(split_address("example.com?q=a:b"), ("example.com", "?q=a:b"));
        assert_eq!(split_address("mailto:me@example.com"), ("", "mailto:me@example.com"));
        assert_eq!(split_address("file:///a"), ("", "file:///a"));
    }
}
