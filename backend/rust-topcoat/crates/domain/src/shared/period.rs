//! The time spans an analytics page can show.

use std::str::FromStr;

use app_core::error::AppError;
use chrono::{Days, NaiveDate};

/// The days a report covers, today included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    Week,
    #[default]
    Month,
    Quarter,
}

impl Period {
    pub const ALL: [Self; 3] = [Self::Week, Self::Month, Self::Quarter];

    #[must_use]
    pub fn days(self) -> u64 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }

    #[must_use]
    pub fn first_day(self, today: NaiveDate) -> NaiveDate {
        today - Days::new(self.days() - 1)
    }
}

impl FromStr for Period {
    type Err = AppError;

    /// The number of days: "7", "30" or "90".
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|period| period.days().to_string() == value)
            .ok_or_else(|| AppError::field("days", "Choose 7, 30 or 90 days."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_period_includes_today() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 10).unwrap();
        let first = "7".parse::<Period>().unwrap().first_day(today);
        assert_eq!(first, NaiveDate::from_ymd_opt(2026, 1, 4).unwrap());
        assert!("8".parse::<Period>().is_err());
    }
}
