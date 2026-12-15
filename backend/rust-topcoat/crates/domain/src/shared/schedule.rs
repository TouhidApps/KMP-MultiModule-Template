//! Content that shows in the app for a while: notices and banners. They
//! share the "Shown" flag, the start and end, the platforms and the image
//! address rule.

use std::str::FromStr;

use app_core::error::{AppError, FieldErrors};
use chrono::{DateTime, Utc};

use crate::{app_status::Platform, files::is_library_path};

/// Where scheduled content is in its life, as of a moment. Worked out from
/// the flag and the clock, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleStatus {
    /// "Shown" is off.
    Hidden,
    /// Shown, but the start is still ahead.
    Scheduled,
    Live,
    /// The end has passed.
    Ended,
}

impl ScheduleStatus {
    /// In the order of the admin's status tabs.
    pub const ALL: [Self; 4] = [Self::Live, Self::Scheduled, Self::Ended, Self::Hidden];

    /// `active`, `starts_at` and `ends_at` as of `now`. An end exactly at
    /// `now` has passed.
    #[must_use]
    pub fn of(
        active: bool,
        starts_at: DateTime<Utc>,
        ends_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Self {
        if !active {
            Self::Hidden
        } else if ends_at.is_some_and(|end| end <= now) {
            Self::Ended
        } else if starts_at > now {
            Self::Scheduled
        } else {
            Self::Live
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Scheduled => "scheduled",
            Self::Live => "live",
            Self::Ended => "ended",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Hidden => "Hidden",
            Self::Scheduled => "Scheduled",
            Self::Live => "Live",
            Self::Ended => "Ended",
        }
    }
}

impl FromStr for ScheduleStatus {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
            .ok_or_else(|| AppError::field("status", "Unknown status."))
    }
}

/// The start (`None`: `now`), with an `ends_at` error when the end is not
/// after it.
pub fn check_schedule(
    errors: &mut FieldErrors,
    starts_at: Option<DateTime<Utc>>,
    ends_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> DateTime<Utc> {
    let starts_at = starts_at.unwrap_or(now);
    if ends_at.is_some_and(|end| end <= starts_at) {
        errors.insert(
            "ends_at".into(),
            vec!["End after the start, or leave it empty.".into()],
        );
    }
    starts_at
}

/// A trimmed image address ([`is_image_url`]), or an error on `field`.
/// Empty is `None`.
pub fn check_image_url(
    errors: &mut FieldErrors,
    field: &str,
    value: &str,
    max_chars: usize,
) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let problem = if value.chars().count() > max_chars {
        format!("Use at most {max_chars} characters.")
    } else if !is_image_url(value) {
        "Use an https:// address or an image from the media library.".to_owned()
    } else {
        return Some(value.to_owned());
    };
    errors.entry(field.to_owned()).or_default().push(problem);
    None
}

/// An image the app and the website can load: an `https://` address, or a
/// media library path (`/files/public/…`).
#[must_use]
pub fn is_image_url(value: &str) -> bool {
    is_https_url(value) || is_library_path(value)
}

/// `https://` followed by at least one character, with no spaces or
/// control characters.
#[must_use]
pub fn is_https_url(value: &str) -> bool {
    value.len() > "https://".len()
        && value.starts_with("https://")
        && !value.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Deduplicated, in [`Platform::ALL`] order; all of them becomes none
/// (every platform, including any added later).
#[must_use]
pub fn normalize_platforms(platforms: &[Platform]) -> Vec<Platform> {
    let chosen: Vec<Platform> = Platform::ALL
        .into_iter()
        .filter(|platform| platforms.contains(platform))
        .collect();
    if chosen.len() == Platform::ALL.len() {
        Vec::new()
    } else {
        chosen
    }
}

/// Whether content for `platforms` (empty: all) shows on `platform`;
/// `None` (platform unknown) gets only content for every platform.
#[must_use]
pub fn shows_on(platforms: &[Platform], platform: Option<Platform>) -> bool {
    platforms.is_empty() || platform.is_some_and(|p| platforms.contains(&p))
}

/// "Android, iOS", or "All platforms".
#[must_use]
pub fn platform_names(platforms: &[Platform]) -> String {
    if platforms.is_empty() {
        "All platforms".to_owned()
    } else {
        platforms
            .iter()
            .map(|platform| platform.label())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_767_225_600, 0).unwrap()
    }

    #[test]
    fn status_follows_the_flag_and_the_clock() {
        let hours = |h| now() + Duration::hours(h);
        assert_eq!(
            ScheduleStatus::of(true, hours(-1), None, now()),
            ScheduleStatus::Live
        );
        assert_eq!(
            ScheduleStatus::of(true, hours(1), None, now()),
            ScheduleStatus::Scheduled
        );
        assert_eq!(
            ScheduleStatus::of(true, hours(-2), Some(now()), now()),
            ScheduleStatus::Ended
        );
        assert_eq!(
            ScheduleStatus::of(false, hours(-1), Some(hours(1)), now()),
            ScheduleStatus::Hidden
        );
        assert_eq!(
            "ended".parse::<ScheduleStatus>().unwrap(),
            ScheduleStatus::Ended
        );
        assert!("gone".parse::<ScheduleStatus>().is_err());
    }

    #[test]
    fn the_window_and_addresses_are_checked() {
        let mut errors = FieldErrors::new();
        assert_eq!(check_schedule(&mut errors, None, None, now()), now());
        assert!(errors.is_empty());
        check_schedule(&mut errors, None, Some(now()), now());
        assert!(errors.contains_key("ends_at"));

        let mut errors = FieldErrors::new();
        assert_eq!(
            check_image_url(&mut errors, "image", " https://cdn.example.com/a.png ", 500)
                .as_deref(),
            Some("https://cdn.example.com/a.png")
        );
        assert_eq!(check_image_url(&mut errors, "image", "", 500), None);
        let library = "/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.png";
        assert_eq!(
            check_image_url(&mut errors, "image", library, 500).as_deref(),
            Some(library)
        );
        assert!(errors.is_empty());
        for bad in [
            "http://x.png",
            "https://",
            "https://a b",
            "javascript:alert(1)",
        ] {
            let mut errors = FieldErrors::new();
            assert_eq!(
                check_image_url(&mut errors, "image", bad, 500),
                None,
                "{bad}"
            );
            assert!(errors.contains_key("image"), "{bad}");
        }
    }

    #[test]
    fn platforms_are_ordered_and_all_means_none() {
        assert_eq!(
            normalize_platforms(&[Platform::Web, Platform::Android, Platform::Web]),
            [Platform::Android, Platform::Web]
        );
        assert_eq!(normalize_platforms(&Platform::ALL), []);
        assert!(shows_on(&[], None));
        assert!(!shows_on(&[Platform::Ios], None));
        assert!(shows_on(&[Platform::Ios], Some(Platform::Ios)));
        assert_eq!(
            platform_names(&[Platform::Android, Platform::Ios]),
            "Android, iOS"
        );
        assert_eq!(platform_names(&[]), "All platforms");
    }
}
