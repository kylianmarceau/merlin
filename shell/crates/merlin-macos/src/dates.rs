//! Dates as the person's Mac writes them (`toLocaleTimeString`,
//! `toLocaleDateString` in the React shell): local time, their locale.

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;

/// `ms` (since the Unix epoch) formatted with `format`, a fixed pattern
/// when `template` is false, else a template the locale arranges.
fn format(ms: f64, format: &str, template: bool) -> String {
    autoreleasepool(|_| {
        let format = NSString::from_str(format);
        // SAFETY: Each message goes to a live Foundation object with the
        // argument types its method takes; `new` and `dateWithTime…`
        // return owned or autoreleased objects kept alive by this pool, and
        // the formatter is retained until the end of the closure.
        unsafe {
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
            let date: *mut AnyObject = msg_send![class!(NSDate), dateWithTimeIntervalSince1970: ms / 1000.0];
            let text: *mut NSString = msg_send![&*formatter, stringFromDate: date];
            if text.is_null() { String::new() } else { (*text).to_string() }
        }
    })
}

/// The local calendar day of `ms`, as "2026-12-10": for telling days apart.
pub fn day_key(ms: f64) -> String {
    format(ms, "yyyy-MM-dd", false)
}

/// The time of day, as "9:41 AM" or "09:41".
pub fn time_of_day(ms: f64) -> String {
    format(ms, "jmm", true)
}

/// The time of day with its seconds, as "9:41:07 AM".
pub fn time_of_day_with_seconds(ms: f64) -> String {
    format(ms, "jmmss", true)
}

/// The day written out, as "Thursday, December 10".
pub fn long_day(ms: f64) -> String {
    format(ms, "EEEEMMMMd", true)
}

/// The date and time, as "12/10/2026, 9:41:07 AM" (`toLocaleString`).
pub fn date_and_time(ms: f64) -> String {
    format(ms, "yMdjmmss", true)
}

#[cfg(test)]
mod tests {
    use super::*;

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
