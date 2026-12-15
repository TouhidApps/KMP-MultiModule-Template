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
    shared::{
        ScheduleStatus, check_https_url, check_localized, check_schedule, is_https_url,
        normalize_platforms, platform_names, shows_on,
    },
};

/// Alt text: what the picture says, for screen readers and as its name in
/// the admin.
pub const MAX_TITLE_CHARS: usize = 80;
pub const MAX_IMAGE_URL_CHARS: usize = 500;
pub const MAX_LINK_CHARS: usize = 500;
/// Priorities run from 0 to this; higher shows first.
pub const MAX_PRIORITY: u8 = 100;
/// Banners the app gets at once, over all placements.
pub const MAX_LIVE: usize = 30;

/// Where a banner shows in the app. The app decides how each looks (a
/// carousel at the top, a card between items, a row in More).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Placement {
    HomeTop,
    HomeFeed,
    More,
}

impl Placement {
    pub const ALL: [Self; 3] = [Self::HomeTop, Self::HomeFeed, Self::More];

    /// Stored value and API `placement`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HomeTop => "home_top",
            Self::HomeFeed => "home_feed",
            Self::More => "more",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::HomeTop => "Home, top",
            Self::HomeFeed => "Home, between items",
            Self::More => "More screen",
        }
    }

    /// The image shape the app expects, for the admin's hint.
    #[must_use]
    pub fn size_hint(self) -> &'static str {
        match self {
            Self::HomeTop => "wide, 1200 × 500",
            Self::HomeFeed => "card, 1200 × 630",
            Self::More => "strip, 1200 × 300",
        }
    }
}

impl FromStr for Placement {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|placement| placement.as_str() == value)
            .ok_or_else(|| AppError::field("placement", "Choose where the banner shows."))
    }
}

impl fmt::Display for Placement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a tap on the banner opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BannerLink {
    /// An `https://` page, opened in the in-app browser.
    Web(String),
    /// An app screen by its route, such as `settings` or `plans/pro`;
    /// written `app:settings`. The app ignores routes it doesn't know.
    Screen(String),
}

impl BannerLink {
    /// Reads `https://…` or `app:route`. Routes are lower-case letters,
    /// digits, `_`, `-` and `/`, starting with a letter or digit.
    pub fn parse(value: &str) -> Result<Self, String> {
        let value = value.trim();
        if value.chars().count() > MAX_LINK_CHARS {
            return Err(format!("Use at most {MAX_LINK_CHARS} characters."));
        }
        if let Some(route) = value.strip_prefix("app:") {
            let valid = route
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                && route.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '/')
                });
            return if valid {
                Ok(Self::Screen(route.to_owned()))
            } else {
                Err(
                    "Write an app screen as app:settings (lower-case letters, digits, _ - /)."
                        .into(),
                )
            };
        }
        if is_https_url(value) {
            Ok(Self::Web(value.to_owned()))
        } else {
            Err("Use an https:// address, or app:screen for a screen in the app.".into())
        }
    }

    /// API `linkType`.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Web(_) => "web",
            Self::Screen(_) => "screen",
        }
    }

    /// The URL, or the route without `app:`.
    #[must_use]
    pub fn target(&self) -> &str {
        match self {
            Self::Web(url) => url,
            Self::Screen(route) => route,
        }
    }
}

impl fmt::Display for BannerLink {
    /// As stored and typed: `https://…` or `app:route`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Web(url) => f.write_str(url),
            Self::Screen(route) => write!(f, "app:{route}"),
        }
    }
}

/// Where a banner is in its life, as of a moment.
pub type BannerStatus = ScheduleStatus;

/// One banner, with every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub id: Uuid,
    /// Alt text per language; the default language's names it in the admin.
    pub title: Localized,
    /// `https://` per language; other languages fall back to the default.
    pub image_url: Localized,
    pub link: Option<BannerLink>,
    pub placement: Placement,
    /// 0–100; higher shows first in its placement.
    pub priority: u8,
    /// Empty means every platform.
    pub platforms: Vec<Platform>,
    pub starts_at: DateTime<Utc>,
    /// `None`: shown until hidden or ended.
    pub ends_at: Option<DateTime<Utc>>,
    /// "Shown" in the admin form.
    pub active: bool,
    /// Taps reported by the app while the banner was live.
    pub clicks: u64,
    /// Goes up by one on every save; a save from an older revision is refused.
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

impl Banner {
    #[must_use]
    pub fn status(&self, now: DateTime<Utc>) -> BannerStatus {
        ScheduleStatus::of(self.active, self.starts_at, self.ends_at, now)
    }

    /// Whether the app on `platform` shows it; `None` (platform unknown)
    /// gets only banners for every platform.
    #[must_use]
    pub fn shows_on(&self, platform: Option<Platform>) -> bool {
        shows_on(&self.platforms, platform)
    }

    /// "Android, iOS", or "All platforms".
    #[must_use]
    pub fn platform_names(&self) -> String {
        platform_names(&self.platforms)
    }
}

impl Keyed for Banner {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// The admin list's tab and placement filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BannerFilter {
    pub status: Option<BannerStatus>,
    pub placement: Option<Placement>,
}

/// What an admin submits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerInput {
    pub title: Localized,
    pub image_url: Localized,
    /// Empty for no link.
    pub link: String,
    pub placement: Placement,
    pub priority: u8,
    pub platforms: Vec<Platform>,
    /// `None`: now.
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub active: bool,
}

/// A checked [`BannerInput`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidBanner {
    pub title: Localized,
    pub image_url: Localized,
    pub link: Option<BannerLink>,
    pub placement: Placement,
    pub priority: u8,
    pub platforms: Vec<Platform>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub active: bool,
}

impl BannerInput {
    /// Trims, keeps offered languages only, and checks every field. Errors
    /// are keyed like the form: `title[en]`, `image_url[bn]`, `link`,
    /// `priority`, `ends_at`.
    pub fn validate(self, locales: &Locales, now: DateTime<Utc>) -> AppResult<ValidBanner> {
        let mut errors = FieldErrors::new();
        let title = check_localized(
            &mut errors,
            "title",
            self.title,
            locales,
            true,
            MAX_TITLE_CHARS,
        );
        let image_url = check_localized(
            &mut errors,
            "image_url",
            self.image_url,
            locales,
            true,
            MAX_IMAGE_URL_CHARS,
        );
        for (locale, url) in image_url.iter() {
            let field = format!("image_url[{locale}]");
            if !errors.contains_key(&field) {
                check_https_url(&mut errors, &field, url, MAX_IMAGE_URL_CHARS);
            }
        }
        let link = self.link.trim();
        let link = if link.is_empty() {
            None
        } else {
            match BannerLink::parse(link) {
                Ok(link) => Some(link),
                Err(problem) => {
                    errors.insert("link".into(), vec![problem]);
                    None
                }
            }
        };
        if self.priority > MAX_PRIORITY {
            errors.insert(
                "priority".into(),
                vec![format!("Use a number from 0 to {MAX_PRIORITY}.")],
            );
        }
        let starts_at = check_schedule(&mut errors, self.starts_at, self.ends_at, now);
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        Ok(ValidBanner {
            title,
            image_url,
            link,
            placement: self.placement,
            priority: self.priority,
            platforms: normalize_platforms(&self.platforms),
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

    fn input() -> BannerInput {
        BannerInput {
            title: Localized::new().with("en", " Pro plan: 20% off "),
            image_url: Localized::new().with("en", "https://cdn.example.com/pro-en.png"),
            link: String::new(),
            placement: Placement::HomeTop,
            priority: 50,
            platforms: Vec::new(),
            starts_at: None,
            ends_at: None,
            active: true,
        }
    }

    #[test]
    fn links_are_web_pages_or_app_screens() {
        assert_eq!(
            BannerLink::parse(" https://example.com/pro "),
            Ok(BannerLink::Web("https://example.com/pro".into()))
        );
        let screen = BannerLink::parse("app:plans/pro").unwrap();
        assert_eq!(screen, BannerLink::Screen("plans/pro".into()));
        assert_eq!((screen.kind(), screen.target()), ("screen", "plans/pro"));
        assert_eq!(screen.to_string(), "app:plans/pro");
        for bad in [
            "http://example.com",
            "app:",
            "app:/settings",
            "app:Settings",
            "app:a b",
            "javascript:alert(1)",
        ] {
            assert!(BannerLink::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_valid_banner_is_trimmed_and_starts_now() {
        let valid = BannerInput {
            title: Localized::new()
                .with("en", " Pro plan ")
                .with("bn", "প্রো প্ল্যান"),
            image_url: Localized::new()
                .with("en", "https://cdn.example.com/en.png")
                .with("bn", "https://cdn.example.com/bn.png"),
            link: "app:settings".into(),
            platforms: vec![Platform::Ios, Platform::Android],
            ..input()
        }
        .validate(&locales(), now())
        .unwrap();

        assert_eq!(valid.title.exact("en"), Some("Pro plan"));
        assert_eq!(
            valid.image_url.exact("bn"),
            Some("https://cdn.example.com/bn.png")
        );
        assert_eq!(valid.link, Some(BannerLink::Screen("settings".into())));
        assert_eq!(valid.platforms, [Platform::Android, Platform::Ios]);
        assert_eq!(valid.starts_at, now());
    }

    #[test]
    fn problems_are_keyed_like_the_form() {
        let cases = [
            (
                BannerInput {
                    title: Localized::new(),
                    ..input()
                },
                "title[en]",
            ),
            (
                BannerInput {
                    image_url: Localized::new(),
                    ..input()
                },
                "image_url[en]",
            ),
            (
                BannerInput {
                    image_url: Localized::new()
                        .with("en", "https://cdn.example.com/en.png")
                        .with("bn", "http://cdn.example.com/bn.png"),
                    ..input()
                },
                "image_url[bn]",
            ),
            (
                BannerInput {
                    link: "ftp://x".into(),
                    ..input()
                },
                "link",
            ),
            (
                BannerInput {
                    priority: 101,
                    ..input()
                },
                "priority",
            ),
            (
                BannerInput {
                    starts_at: Some(now() + Duration::hours(2)),
                    ends_at: Some(now() + Duration::hours(1)),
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
    fn placements_parse() {
        assert_eq!(
            "home_feed".parse::<Placement>().unwrap(),
            Placement::HomeFeed
        );
        assert!("sidebar".parse::<Placement>().is_err());
        assert_eq!(Placement::More.to_string(), "more");
    }
}
