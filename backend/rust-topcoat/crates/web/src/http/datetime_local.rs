//! `<input type="datetime-local">` values. The admin panel shows and reads
//! them in UTC, as the rest of the panel's times; the label says so.

use app_core::error::AppError;
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};

const FORMATS: [&str; 2] = ["%Y-%m-%dT%H:%M", "%Y-%m-%dT%H:%M:%S"];

/// `2026-02-01T09:30` → that minute in UTC; empty → `None`. A value the
/// browser would never send is a field error on `field`.
pub fn parse_datetime_local(
    raw: &str,
    field: &str,
    empty_means: &str,
) -> Result<Option<DateTime<Utc>>, AppError> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    FORMATS
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(raw, format).ok())
        .map(|parsed| Some(Utc.from_utc_datetime(&parsed)))
        .ok_or_else(|| {
            AppError::field(
                field,
                &format!("Enter a date and time, or leave it empty for {empty_means}."),
            )
        })
}

/// The input's `value` for `at`, to the minute; empty for `None`.
#[must_use]
pub fn datetime_local_value(at: Option<DateTime<Utc>>) -> String {
    at.map(|at| at.format("%Y-%m-%dT%H:%M").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_to_the_minute_in_utc() {
        let at = parse_datetime_local("2026-02-01T09:30", "starts_at", "now")
            .unwrap()
            .unwrap();
        assert_eq!(at.to_rfc3339(), "2026-02-01T09:30:00+00:00");
        assert_eq!(datetime_local_value(Some(at)), "2026-02-01T09:30");
        assert_eq!(datetime_local_value(None), "");
    }

    #[test]
    fn empty_is_none_and_nonsense_is_a_field_error() {
        assert_eq!(parse_datetime_local("  ", "x", "now").unwrap(), None);
        assert!(parse_datetime_local("2026-02-01T09:30:15", "x", "now").is_ok());
        let error = parse_datetime_local("tomorrow", "ends_at", "no end").unwrap_err();
        assert!(
            matches!(error, AppError::Validation(f) if f["ends_at"][0].ends_with("for no end."))
        );
    }
}
