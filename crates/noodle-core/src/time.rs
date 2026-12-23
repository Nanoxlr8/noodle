//! Time as the engine sees it. The host reads the clocks; the core never does.

use chrono::{NaiveDateTime, NaiveTime};

pub const SECOND: u64 = 1000;
pub const MINUTE: u64 = 60 * SECOND;

/// One reading of the clocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    /// Milliseconds on a clock that only moves forward. All durations use it.
    pub mono: u64,
    /// Milliseconds since 1970 in UTC. Used for what is saved across restarts.
    pub unix: i64,
    /// Local wall-clock time. Used for dates and work hours.
    pub local: NaiveDateTime,
}

/// Parses "HH:MM".
pub fn parse_hhmm(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text, "%H:%M").ok()
}

/// Rounds milliseconds up to whole minutes, so "less than a minute" still reads as 1.
pub fn minutes_up(ms: u64) -> u32 {
    ms.div_ceil(MINUTE) as u32
}

/// A clock that runs only while it is told to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stopwatch {
    banked: u64,
    since: Option<u64>,
}

impl Stopwatch {
    pub fn run(&mut self, at: u64) {
        self.since.get_or_insert(at);
    }

    pub fn stop(&mut self, at: u64) {
        self.banked = self.elapsed(at);
        self.since = None;
    }

    pub fn elapsed(&self, at: u64) -> u64 {
        self.banked + self.since.map_or(0, |since| at.saturating_sub(since))
    }

    pub fn is_running(&self) -> bool {
        self.since.is_some()
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use chrono::{Duration, NaiveDate};

    /// 2026-03-02 is a Monday; tests start at 10:00.
    pub fn at(mono: u64) -> Now {
        let start = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap().and_hms_opt(10, 0, 0).unwrap();
        Now { mono, unix: 1_772_445_600_000 + mono as i64, local: start + Duration::milliseconds(mono as i64) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopwatch_counts_only_while_running() {
        let mut watch = Stopwatch::default();
        assert_eq!(watch.elapsed(500), 0);
        watch.run(1000);
        watch.run(1500);
        assert_eq!(watch.elapsed(2000), 1000);
        watch.stop(3000);
        watch.stop(9000);
        assert_eq!(watch.elapsed(9000), 2000);
        watch.run(10_000);
        assert_eq!(watch.elapsed(10_500), 2500);
    }

    #[test]
    fn minutes_round_up() {
        assert_eq!(minutes_up(0), 0);
        assert_eq!(minutes_up(1), 1);
        assert_eq!(minutes_up(60_000), 1);
        assert_eq!(minutes_up(60_001), 2);
    }

    #[test]
    fn hhmm() {
        assert_eq!(parse_hhmm("09:30"), NaiveTime::from_hms_opt(9, 30, 0));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("nine"), None);
    }
}
