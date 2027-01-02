//! Clear Browsing Data's time ranges (`lib/clearData.ts`), and what goes.

use merlin_protocol::vocabulary::ClearDataType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearRange {
    Hour,
    Day,
    Week,
    Month,
    All,
}

impl ClearRange {
    pub const ALL: [Self; 5] = [Self::Hour, Self::Day, Self::Week, Self::Month, Self::All];

    pub const fn value(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Hour => "Last hour",
            Self::Day => "Last 24 hours",
            Self::Week => "Last 7 days",
            Self::Month => "Last 4 weeks",
            Self::All => "All time",
        }
    }

    const fn ms(self) -> f64 {
        const HOUR: f64 = 3_600_000.0;
        match self {
            Self::Hour => HOUR,
            Self::Day => 24.0 * HOUR,
            Self::Week => 7.0 * 24.0 * HOUR,
            Self::Month => 28.0 * 24.0 * HOUR,
            Self::All => 0.0,
        }
    }

    /// The `since` `privacy.clearData` takes for a range ending `now_ms`:
    /// seconds since the Unix epoch, 0 for all time.
    pub fn since(self, now_ms: f64) -> f64 {
        if self == Self::All { 0.0 } else { (now_ms - self.ms()) / 1000.0 }
    }
}

/// What goes when `types` are cleared from `range`, to follow "Clear":
/// "history and cookies from the last hour".
pub fn what_goes(types: &[ClearDataType], range: ClearRange) -> String {
    let names: Vec<&str> = types
        .iter()
        .map(|kind| match kind {
            ClearDataType::History => "history",
            ClearDataType::Cookies => "cookies",
            ClearDataType::Cache => "cached files",
        })
        .collect();
    let listed = match names.as_slice() {
        [] => return "nothing".to_owned(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    match range {
        ClearRange::All => format!("all {listed}"),
        _ => format!("{listed} from the {}", range.title().to_lowercase()),
    }
}

/// The same as a line of its own: "History and cookies from the last hour".
pub fn what_goes_alone(types: &[ClearDataType], range: ClearRange) -> String {
    let goes = what_goes(types, range);
    goes[..1].to_uppercase() + &goes[1..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_is_said_in_words() {
        use ClearDataType::{Cache, Cookies, History};
        assert_eq!(what_goes(&[History], ClearRange::Hour), "history from the last hour");
        assert_eq!(what_goes(&[History, Cookies], ClearRange::Week), "history and cookies from the last 7 days");
        assert_eq!(
            what_goes(&[History, Cookies, Cache], ClearRange::Day),
            "history, cookies and cached files from the last 24 hours"
        );
        assert_eq!(what_goes(&[Cookies, Cache], ClearRange::All), "all cookies and cached files");
        assert_eq!(what_goes_alone(&[Cookies, Cache], ClearRange::Hour), "Cookies and cached files from the last hour");
    }

    #[test]
    fn each_range_clears_from_that_long_before_now_in_seconds_all_time_is_0() {
        let now = 1_795_521_600_000.0;
        assert_eq!(ClearRange::Hour.since(now), now / 1000.0 - 3600.0);
        assert_eq!(ClearRange::Day.since(now), now / 1000.0 - 86_400.0);
        assert_eq!(ClearRange::Week.since(now), now / 1000.0 - 7.0 * 86_400.0);
        assert_eq!(ClearRange::Month.since(now), now / 1000.0 - 28.0 * 86_400.0);
        assert_eq!(ClearRange::All.since(now), 0.0);
        assert_eq!(ClearRange::ALL.map(ClearRange::value), ["hour", "day", "week", "month", "all"]);
    }
}
