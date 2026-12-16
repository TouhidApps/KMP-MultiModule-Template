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

/// `850 B`, `12.4 KB`, `3.1 MB` (1 KB = 1024 bytes, as file managers show).
#[must_use]
pub fn file_size(bytes: i64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    #[allow(clippy::cast_precision_loss, reason = "one decimal is shown")]
    let mut size = bytes as f64 / 1024.0;
    let mut unit = 0;
    while size >= 1024.0 && unit + 1 < UNITS.len() {
        size /= 1024.0;
        unit += 1;
    }
    format!("{size:.1} {}", UNITS[unit])
}

/// `1,234,567`.
#[must_use]
pub fn number(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(file_size(850), "850 B");
        assert_eq!(file_size(12_698), "12.4 KB");
        assert_eq!(file_size(3_250_586), "3.1 MB");
    }

    #[test]
    fn big_numbers_are_grouped() {
        for (value, text) in [
            (0, "0"),
            (999, "999"),
            (1_000, "1,000"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(number(value), text);
        }
    }

    #[test]
    fn formats_in_utc() {
        let at = DateTime::from_timestamp(1_769_854_500, 0).unwrap();
        assert_eq!(date_time(at), "2026-01-31 10:15 UTC");
        assert_eq!(relative_or_never(None), "Never");
    }
}
