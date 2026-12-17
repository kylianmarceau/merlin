//! Clear Browsing Data's time ranges (`lib/clearData.ts`).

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

#[cfg(test)]
mod tests {
    use super::*;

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
