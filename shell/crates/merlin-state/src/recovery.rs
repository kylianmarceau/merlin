//! How often the shell rebuilds its interface by itself after a failure
//! outside drawing (the React host's bridge reload): at most three times a
//! minute, so a failure that repeats shows the error boundary instead of
//! rebuilding forever. Time is passed in milliseconds.

use std::collections::VecDeque;
use std::io::Write;
use std::path::Path;

/// Automatic recoveries allowed in [`WINDOW_MS`].
pub const LIMIT: usize = 3;
/// The stretch the limit counts over.
pub const WINDOW_MS: u64 = 60_000;

/// The recoveries made in the last minute.
#[derive(Clone, Debug, Default)]
pub struct Recoveries {
    made: VecDeque<u64>,
}

impl Recoveries {
    /// Whether another recovery may run at `now`, counting it if so.
    pub fn allow(&mut self, now: u64) -> bool {
        while self.made.front().is_some_and(|&at| now.saturating_sub(at) >= WINDOW_MS) {
            self.made.pop_front();
        }
        if self.made.len() >= LIMIT {
            return false;
        }
        self.made.push_back(now);
        true
    }
}

/// The error log starts again past this size.
pub const LOG_LIMIT: u64 = 256 * 1024;

/// Adds `entry` to the error log, making its folder if need be.
pub fn append_to_log(log: &Path, entry: &str) -> std::io::Result<()> {
    if let Some(folder) = log.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if std::fs::metadata(log).is_ok_and(|file| file.len() > LOG_LIMIT) {
        std::fs::remove_file(log)?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(log)?.write_all(entry.as_bytes())
}

/// `ms` since the Unix epoch as ISO 8601 in UTC, as JavaScript's
/// `toISOString` writes it.
pub fn iso_time(ms: u64) -> String {
    let (days, rest) = (ms / 86_400_000, ms % 86_400_000);
    // Howard Hinnant's days-to-civil.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let (h, m, s, milli) = (rest / 3_600_000, rest / 60_000 % 60, rest / 1000 % 60, rest % 1000);
    format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{milli:03}Z")
}

/// What "Copy Diagnostics" copies when a window's interface failed
/// (`interfaceDiagnostics`): the version, the window, when, the message and
/// where it came from. Nothing from pages.
pub fn interface_diagnostics(
    window_id: &str,
    version: Option<&str>,
    message: &str,
    at_ms: u64,
    location: Option<&str>,
) -> String {
    let mut lines = vec![
        format!("Merlin {}: the interface failed in window {window_id}", version.unwrap_or("(development build)")),
        format!("At {}", iso_time(at_ms)),
        String::new(),
        format!("panic: {message}"),
    ];
    if let Some(location) = location {
        lines.extend([String::new(), "At:".into(), format!("  {location}")]);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_a_minute_then_the_boundary() {
        let mut r = Recoveries::default();
        assert!(r.allow(0) && r.allow(10_000) && r.allow(20_000));
        assert!(!r.allow(30_000), "a fourth within the minute is refused");
        assert!(!r.allow(59_999));
        assert!(r.allow(60_000), "the first has aged out");
        assert!(!r.allow(60_001));
    }

    #[test]
    fn diagnostics_read_like_the_react_shells() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(1_796_817_600_123), "2026-12-09T12:00:00.123Z");
        assert_eq!(iso_time(951_782_400_000), "2000-02-29T00:00:00.000Z");
        let text = interface_diagnostics("w1", Some("0.6.0"), "boom", 0, Some("src/x.rs:1:2"));
        assert_eq!(
            text,
            "Merlin 0.6.0: the interface failed in window w1\nAt 1970-01-01T00:00:00.000Z\n\npanic: boom\n\nAt:\n  src/x.rs:1:2"
        );
        assert!(interface_diagnostics("w1", None, "boom", 0, None).starts_with("Merlin (development build)"));
    }

    #[test]
    fn the_error_log_gathers_entries_and_starts_again_when_it_is_full() {
        let folder = std::env::temp_dir().join(format!("merlin-error-log-{}", std::process::id()));
        let log = folder.join("Logs/interface-errors.log");
        let read = || std::fs::read_to_string(&log).unwrap();
        append_to_log(&log, "one\n").unwrap();
        append_to_log(&log, "two\n").unwrap();
        assert_eq!(read(), "one\ntwo\n");
        append_to_log(&log, &"x".repeat(LOG_LIMIT as usize)).unwrap();
        append_to_log(&log, "after\n").unwrap();
        assert_eq!(read(), "after\n");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
