use std::{fmt, str::FromStr};

use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{
    app_status::Platform,
    shared::{check_localized, check_markdown},
};

pub const MAX_TITLE_CHARS: usize = 120;
/// Notices are short; link to a page for more.
pub const MAX_BODY_CHARS: usize = 2_000;
pub const MAX_IMAGE_URL_CHARS: usize = 500;
/// Notices the app gets at once, most important first.
pub const MAX_LIVE: usize = 20;

/// How much a notice matters. The app styles it to match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    /// Shown first, and the app offers no close button.
    Critical,
}

impl Severity {
    pub const ALL: [Self; 3] = [Self::Info, Self::Warning, Self::Critical];

    /// Stored value and API `severity`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Warning => "Warning",
            Self::Critical => "Critical",
        }
    }

    /// Whether users may close the notice in the app.
    #[must_use]
    pub fn dismissible(self) -> bool {
        self != Self::Critical
    }
}

impl FromStr for Severity {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|severity| severity.as_str() == value)
            .ok_or_else(|| AppError::field("severity", "Choose info, warning or critical."))
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where a notice is in its life, as of a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeStatus {
    /// "Shown" is off.
    Hidden,
    /// Shown, but `starts_at` is still ahead.
    Scheduled,
    Live,
    /// `ends_at` has passed.
    Ended,
}

impl NoticeStatus {
    pub const ALL: [Self; 4] = [Self::Live, Self::Scheduled, Self::Ended, Self::Hidden];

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

impl FromStr for NoticeStatus {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
            .ok_or_else(|| AppError::field("status", "Unknown status."))
    }
}

/// One notice, with every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub id: Uuid,
    pub title: Localized,
    /// Markdown in the allowed subset.
    pub body: Localized,
    /// `https://` only.
    pub image_url: Option<String>,
    pub severity: Severity,
    /// Empty means every platform.
    pub platforms: Vec<Platform>,
    pub starts_at: DateTime<Utc>,
    /// `None`: shown until hidden or ended.
    pub ends_at: Option<DateTime<Utc>>,
    /// "Shown" in the admin form.
    pub active: bool,
    /// Goes up by one on every save; a save from an older revision is refused.
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

impl Notice {
    #[must_use]
    pub fn status(&self, now: DateTime<Utc>) -> NoticeStatus {
        if !self.active {
            NoticeStatus::Hidden
        } else if self.ends_at.is_some_and(|end| end <= now) {
            NoticeStatus::Ended
        } else if self.starts_at > now {
            NoticeStatus::Scheduled
        } else {
            NoticeStatus::Live
        }
    }

    /// Whether the app on `platform` shows it; `None` (platform unknown)
    /// gets only notices for every platform.
    #[must_use]
    pub fn shows_on(&self, platform: Option<Platform>) -> bool {
        self.platforms.is_empty() || platform.is_some_and(|p| self.platforms.contains(&p))
    }

    /// "Android, iOS", or "All platforms".
    #[must_use]
    pub fn platform_names(&self) -> String {
        if self.platforms.is_empty() {
            "All platforms".to_owned()
        } else {
            self.platforms
                .iter()
                .map(|platform| platform.label())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }
}

impl Keyed for Notice {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// The admin list's tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoticeFilter {
    pub status: Option<NoticeStatus>,
}

/// What an admin submits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeInput {
    pub title: Localized,
    pub body: Localized,
    /// Empty for no image.
    pub image_url: String,
    pub severity: Severity,
    pub platforms: Vec<Platform>,
    /// `None`: now.
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub active: bool,
}

/// A checked [`NoticeInput`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidNotice {
    pub title: Localized,
    pub body: Localized,
    pub image_url: Option<String>,
    pub severity: Severity,
    pub platforms: Vec<Platform>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub active: bool,
}

impl NoticeInput {
    /// Trims, keeps offered languages only, and checks every field. Errors
    /// are keyed like the form: `title[en]`, `body[bn]`, `image_url`,
    /// `ends_at`. Platforms come back in a fixed order; all of them is
    /// stored as none (every platform, including any added later).
    pub fn validate(self, locales: &Locales, now: DateTime<Utc>) -> AppResult<ValidNotice> {
        let mut errors = FieldErrors::new();
        let title = check_localized(
            &mut errors,
            "title",
            self.title,
            locales,
            true,
            MAX_TITLE_CHARS,
        );
        let body = check_localized(
            &mut errors,
            "body",
            self.body,
            locales,
            true,
            MAX_BODY_CHARS,
        );
        for (locale, text) in body.iter() {
            if let Err(problem) = check_markdown(text) {
                errors
                    .entry(format!("body[{locale}]"))
                    .or_default()
                    .push(problem);
            }
        }
        let image_url = self.image_url.trim().to_owned();
        if !image_url.is_empty() {
            let problem = if image_url.chars().count() > MAX_IMAGE_URL_CHARS {
                Some(format!("Use at most {MAX_IMAGE_URL_CHARS} characters."))
            } else if !image_url.starts_with("https://")
                || image_url.len() <= "https://".len()
                || image_url
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control())
            {
                Some("Use an https:// address of an image.".to_owned())
            } else {
                None
            };
            if let Some(problem) = problem {
                errors.insert("image_url".into(), vec![problem]);
            }
        }
        let starts_at = self.starts_at.unwrap_or(now);
        if self.ends_at.is_some_and(|end| end <= starts_at) {
            errors.insert(
                "ends_at".into(),
                vec!["End after the start, or leave it empty.".into()],
            );
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        let mut platforms: Vec<Platform> = Platform::ALL
            .into_iter()
            .filter(|platform| self.platforms.contains(platform))
            .collect();
        if platforms.len() == Platform::ALL.len() {
            platforms.clear();
        }
        Ok(ValidNotice {
            title,
            body,
            image_url: (!image_url.is_empty()).then_some(image_url),
            severity: self.severity,
            platforms,
            starts_at,
            ends_at: self.ends_at,
            active: self.active,
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_767_225_600, 0).unwrap()
    }

    fn locales() -> Locales {
        Locales::parse("en,bn").unwrap()
    }

    fn input() -> NoticeInput {
        NoticeInput {
            title: Localized::new().with("en", " New: dark mode "),
            body: Localized::new().with("en", "Turn it on in **Settings**."),
            image_url: String::new(),
            severity: Severity::Info,
            platforms: Vec::new(),
            starts_at: None,
            ends_at: None,
            active: true,
        }
    }

    fn notice(starts: i64, ends: Option<i64>, active: bool) -> Notice {
        let valid = input().validate(&locales(), now()).unwrap();
        Notice {
            id: Uuid::now_v7(),
            title: valid.title,
            body: valid.body,
            image_url: None,
            severity: Severity::Info,
            platforms: Vec::new(),
            starts_at: now() + Duration::hours(starts),
            ends_at: ends.map(|hours| now() + Duration::hours(hours)),
            active,
            revision: 1,
            created_at: now(),
            updated_at: now(),
            updated_by: None,
        }
    }

    #[test]
    fn status_follows_the_flag_and_the_clock() {
        assert_eq!(notice(-1, None, true).status(now()), NoticeStatus::Live);
        assert_eq!(notice(1, None, true).status(now()), NoticeStatus::Scheduled);
        assert_eq!(
            notice(-2, Some(0), true).status(now()),
            NoticeStatus::Ended,
            "ends exactly now"
        );
        assert_eq!(
            notice(-1, Some(1), false).status(now()),
            NoticeStatus::Hidden
        );
    }

    #[test]
    fn platforms_and_unknown_apps() {
        let mut android = notice(-1, None, true);
        android.platforms = vec![Platform::Android];
        let everywhere = notice(-1, None, true);

        assert!(android.shows_on(Some(Platform::Android)));
        assert!(!android.shows_on(Some(Platform::Ios)));
        assert!(!android.shows_on(None));
        assert!(everywhere.shows_on(None));
        assert_eq!(android.platform_names(), "Android");
        assert_eq!(everywhere.platform_names(), "All platforms");
    }

    #[test]
    fn a_valid_notice_is_trimmed_starts_now_and_keeps_platforms_in_order() {
        let valid = NoticeInput {
            platforms: vec![Platform::Web, Platform::Android, Platform::Web],
            image_url: " https://cdn.example.com/a.png ".into(),
            ..input()
        }
        .validate(&locales(), now())
        .unwrap();
        let all = NoticeInput {
            platforms: Platform::ALL.to_vec(),
            ..input()
        }
        .validate(&locales(), now())
        .unwrap();

        assert_eq!(valid.title.exact("en"), Some("New: dark mode"));
        assert_eq!(valid.starts_at, now());
        assert_eq!(valid.platforms, [Platform::Android, Platform::Web]);
        assert_eq!(
            valid.image_url.as_deref(),
            Some("https://cdn.example.com/a.png")
        );
        assert!(all.platforms.is_empty(), "every platform is stored as none");
    }

    #[test]
    fn problems_are_keyed_like_the_form() {
        let cases = [
            (
                NoticeInput {
                    title: Localized::new(),
                    ..input()
                },
                "title[en]",
            ),
            (
                NoticeInput {
                    body: Localized::new().with("en", "<script>x</script>"),
                    ..input()
                },
                "body[en]",
            ),
            (
                NoticeInput {
                    image_url: "http://example.com/a.png".into(),
                    ..input()
                },
                "image_url",
            ),
            (
                NoticeInput {
                    image_url: "javascript:alert(1)".into(),
                    ..input()
                },
                "image_url",
            ),
            (
                NoticeInput {
                    starts_at: Some(now() + Duration::hours(2)),
                    ends_at: Some(now() + Duration::hours(1)),
                    ..input()
                },
                "ends_at",
            ),
            (
                NoticeInput {
                    ends_at: Some(now()),
                    ..input()
                },
                "ends_at",
            ),
        ];
        for (case, field) in cases {
            let result = case.validate(&locales(), now());
            assert!(
                matches!(&result, Err(AppError::Validation(f)) if f.contains_key(field)),
                "{field}: {result:?}"
            );
        }
    }

    #[test]
    fn severities_and_statuses_parse() {
        assert_eq!("critical".parse::<Severity>().unwrap(), Severity::Critical);
        assert!(!Severity::Critical.dismissible());
        assert!(Severity::Warning.dismissible());
        assert!(
            Severity::Critical > Severity::Warning,
            "critical sorts first when descending"
        );
        assert!("urgent".parse::<Severity>().is_err());
        assert_eq!(
            "ended".parse::<NoticeStatus>().unwrap(),
            NoticeStatus::Ended
        );
    }
}
