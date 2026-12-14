use chrono::{DateTime, Utc};

/// `2026-01-31 10:15 UTC`. Admin screens always show UTC to avoid confusion
/// between admins in different time zones.
#[must_use]
pub fn date_time(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M UTC").to_string()
}

#[must_use]
pub fn relative_or_never(at: Option<DateTime<Utc>>) -> String {
    at.map_or_else(|| "Never".to_owned(), date_time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_in_utc() {
        let at = DateTime::from_timestamp(1_769_854_500, 0).unwrap();
        assert_eq!(date_time(at), "2026-01-31 10:15 UTC");
        assert_eq!(relative_or_never(None), "Never");
    }
}
