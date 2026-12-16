//! What the app error monitor and the server error log have in common.

use std::str::FromStr;

use app_core::error::AppError;
use chrono::{DateTime, Duration, DurationRound, Utc};

/// The start of the hour: counts are kept per hour.
#[must_use]
pub fn hour_of(at: DateTime<Utc>) -> DateTime<Utc> {
    at.duration_trunc(Duration::hours(1)).unwrap_or(at)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorStatus {
    Open,
    /// Fixed. Opens again by itself when the error is back.
    Resolved,
    /// Known and accepted: counted, but never alerted.
    Ignored,
}

impl ErrorStatus {
    pub const ALL: [Self; 3] = [Self::Open, Self::Resolved, Self::Ignored];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
            Self::Ignored => "ignored",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Resolved => "Resolved",
            Self::Ignored => "Ignored",
        }
    }
}

impl FromStr for ErrorStatus {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
            .ok_or_else(|| AppError::field("status", "Unknown status."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_start_at_the_full_hour() {
        let hour = DateTime::from_timestamp(1_767_225_600, 0).unwrap();
        assert_eq!(hour_of(hour + Duration::minutes(59)), hour);
    }
}
