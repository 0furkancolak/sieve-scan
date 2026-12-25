use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
const TEXT_LENGTH: usize = "2027-01-31".len();

/// A calendar day in UTC, so that every computer agrees on it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Date {
    year: u32,
    month: u32,
    day: u32,
}

impl Date {
    /// Reads exactly the form `2027-01-31`.
    pub fn parse(text: &str) -> Option<Self> {
        let is_well_formed = text.len() == TEXT_LENGTH
            && text.bytes().enumerate().all(|(index, byte)| match index {
                4 | 7 => byte == b'-',
                _ => byte.is_ascii_digit(),
            });
        if !is_well_formed {
            return None;
        }
        let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().ok();
        let date = Self { year: number(0..4)?, month: number(5..7)?, day: number(8..10)? };
        let is_real =
            (1..=12).contains(&date.month) && (1..=days_in(date.year, date.month)).contains(&date.day);
        is_real.then_some(date)
    }

    pub fn today() -> Self {
        // A clock before 1970 is broken. Treating it as 1970 only keeps dates valid.
        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Self::after_days(elapsed.as_secs() / SECONDS_PER_DAY)
    }

    /// Counts from 1970-01-01.
    fn after_days(mut days: u64) -> Self {
        let mut date = Self { year: 1970, month: 1, day: 1 };
        while days >= days_in_year(date.year) {
            days -= days_in_year(date.year);
            date.year += 1;
        }
        while days >= u64::from(days_in(date.year, date.month)) {
            days -= u64::from(days_in(date.year, date.month));
            date.month += 1;
        }
        // Less than a month is left.
        date.day += days as u32;
        date
    }
}

fn is_leap(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn days_in_year(year: u32) -> u64 {
    if is_leap(year) { 366 } else { 365 }
}

fn days_in(year: u32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}
