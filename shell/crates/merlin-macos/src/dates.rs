//! Dates as the person's Mac writes them (`toLocaleTimeString`,
//! `toLocaleDateString` in the React shell): local time, their locale.

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;

/// A short-lived group of formatters for one history render. Recreating
/// these on the next render picks up locale and time zone changes.
#[derive(Debug, Default)]
pub struct HistoryDates {
    day: Option<Retained<AnyObject>>,
    long: Option<Retained<AnyObject>>,
    time: Option<Retained<AnyObject>>,
}

impl HistoryDates {
    pub fn day_key(&mut self, ms: f64) -> String {
        format_with(&mut self.day, ms, "yyyy-MM-dd", false)
    }

    pub fn long_day(&mut self, ms: f64) -> String {
        format_with(&mut self.long, ms, "EEEEMMMMd", true)
    }

    pub fn time_of_day(&mut self, ms: f64) -> String {
        format_with(&mut self.time, ms, "jmm", true)
    }
}

/// `ms` (since the Unix epoch) formatted with a fixed pattern or a
/// locale-dependent template. Each slot is used with a single pattern.
fn format_with(slot: &mut Option<Retained<AnyObject>>, ms: f64, format: &str, template: bool) -> String {
    autoreleasepool(|_| {
        // SAFETY: Each message goes to a live Foundation object with the
        // argument types its method takes; `new` and `dateWithTime…`
        // return owned or autoreleased objects kept alive by this pool, and
        // the formatter is retained until the end of the closure.
        unsafe {
            if slot.is_none() {
                let format = NSString::from_str(format);
                let formatter: Option<Retained<AnyObject>> = msg_send![class!(NSDateFormatter), new];
                let Some(formatter) = formatter else { return String::new() };
                let pattern: *mut NSString = if template {
                    let locale: *mut AnyObject = msg_send![class!(NSLocale), currentLocale];
                    msg_send![class!(NSDateFormatter), dateFormatFromTemplate: &*format, options: 0usize, locale: locale]
                } else {
                    let posix = NSString::from_str("en_US_POSIX");
                    let locale: *mut AnyObject = msg_send![class!(NSLocale), localeWithLocaleIdentifier: &*posix];
                    let () = msg_send![&*formatter, setLocale: locale];
                    Retained::as_ptr(&format).cast_mut()
                };
                if pattern.is_null() {
                    return String::new();
                }
                let () = msg_send![&*formatter, setDateFormat: pattern];
                *slot = Some(formatter);
            }
            let Some(formatter) = slot.as_deref() else { return String::new() };
            let date: *mut AnyObject = msg_send![class!(NSDate), dateWithTimeIntervalSince1970: ms / 1000.0];
            let text: *mut NSString = msg_send![formatter, stringFromDate: date];
            if text.is_null() { String::new() } else { (*text).to_string() }
        }
    })
}

/// The local calendar day of `ms`, as "2026-12-10": for telling days apart.
pub fn day_key(ms: f64) -> String {
    HistoryDates::default().day_key(ms)
}

/// The time of day, as "9:41 AM" or "09:41".
pub fn time_of_day(ms: f64) -> String {
    HistoryDates::default().time_of_day(ms)
}

/// The time of day with its seconds, as "9:41:07 AM".
pub fn time_of_day_with_seconds(ms: f64) -> String {
    format_with(&mut None, ms, "jmmss", true)
}

/// The day written out, as "Thursday, December 10".
pub fn long_day(ms: f64) -> String {
    HistoryDates::default().long_day(ms)
}

/// The date and time, as "12/10/2026, 9:41:07 AM" (`toLocaleString`).
pub fn date_and_time(ms: f64) -> String {
    format_with(&mut None, ms, "yMdjmmss", true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_reuses_formatters_without_reusing_the_previous_value() {
        let mut dates = HistoryDates::default();
        for ms in [0.0, 1_796_904_000_000.0, 86_430_000.0, 0.0] {
            assert_eq!(dates.day_key(ms), day_key(ms));
            assert_eq!(dates.long_day(ms), long_day(ms));
            assert_eq!(dates.time_of_day(ms), time_of_day(ms));
        }
    }

    #[test]
    fn days_and_times_are_written() {
        // Noon UTC on 10 December 2026 is still the 10th in almost every zone.
        let noon = 1_796_904_000_000.0;
        assert_eq!(day_key(noon).len(), 10);
        assert!(day_key(noon).starts_with("2026-12-1"), "{}", day_key(noon));
        assert!(time_of_day(noon).contains(':') || time_of_day(noon).contains('.'), "{}", time_of_day(noon));
        assert!(!long_day(noon).is_empty());
    }
}
