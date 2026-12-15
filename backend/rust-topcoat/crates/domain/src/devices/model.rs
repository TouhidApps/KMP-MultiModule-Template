use app_core::{
    error::{AppResult, Validator},
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::app_status::Platform;

const MAX_TEXT: usize = 100;
const MAX_PUSH_TOKEN: usize = 4096;

/// One install of the app. The app makes `installation_id` once (a random
/// UUID kept in its storage) and sends it on every start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: Uuid,
    pub installation_id: Uuid,
    /// The signed-in user at the last check-in; `None` when signed out.
    pub user_id: Option<Uuid>,
    /// For the admin list; filled by the repository.
    pub user_email: Option<String>,
    pub platform: Platform,
    pub app_version: String,
    pub build: u32,
    pub os_version: Option<String>,
    pub model: Option<String>,
    /// BCP 47, e.g. `bn-BD`.
    pub locale: Option<String>,
    /// The FCM registration token; `None` when push is off or not granted.
    pub push_token: Option<String>,
    /// The app says it is a UAT or debug build (`testBuild`), at its last
    /// check-in. Release builds never send it.
    pub test_build: bool,
    /// An admin marked it as a test device (a QA phone on a release build).
    pub test_marked: bool,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
}

impl Device {
    /// A test device gets test sends of pushes: a test build, or marked by
    /// an admin. It gets normal pushes too.
    #[must_use]
    pub fn is_test(&self) -> bool {
        self.test_build || self.test_marked
    }

    /// "Android · 1.2.0 (12)".
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "{} · {} ({})",
            self.platform.label(),
            self.app_version,
            self.build
        )
    }
}

impl Keyed for Device {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// What the app sends on start, after signing in or out, and when its push
/// token changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCheckIn {
    pub installation_id: Uuid,
    pub platform: Platform,
    pub app_version: String,
    pub build: u32,
    pub os_version: Option<String>,
    pub model: Option<String>,
    pub locale: Option<String>,
    pub push_token: Option<String>,
    /// `testBuild`: a UAT or debug build of the app.
    pub test_build: bool,
}

fn clean(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

impl DeviceCheckIn {
    /// Trims the texts and checks their sizes.
    pub fn validate(self) -> AppResult<Self> {
        let check_in = Self {
            app_version: self.app_version.trim().to_owned(),
            os_version: clean(self.os_version),
            model: clean(self.model),
            locale: clean(self.locale),
            push_token: clean(self.push_token),
            ..self
        };
        let short = |value: &Option<String>| value.as_ref().is_none_or(|v| v.len() <= MAX_TEXT);
        let mut rules = Validator::new();
        rules
            .check(
                !check_in.app_version.is_empty() && check_in.app_version.len() <= 32,
                "appVersion",
                "Send the app version, like 1.2.0.",
            )
            .check(short(&check_in.os_version), "osVersion", "Too long.")
            .check(short(&check_in.model), "model", "Too long.")
            .check(
                check_in.locale.as_ref().is_none_or(|locale| {
                    locale.len() <= 35
                        && locale
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                }),
                "locale",
                "Send a language tag, like bn-BD.",
            )
            .check(
                check_in
                    .push_token
                    .as_ref()
                    .is_none_or(|token| token.len() <= MAX_PUSH_TOKEN),
                "pushToken",
                "Too long.",
            );
        rules.finish()?;
        Ok(check_in)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceFilter {
    /// Matches the user's email, the model or the app version.
    pub search: Option<String>,
    pub platform: Option<Platform>,
    pub user_id: Option<Uuid>,
    /// Only test devices ([`Device::is_test`]).
    pub test_only: bool,
}

impl DeviceFilter {
    #[must_use]
    pub fn new(search: Option<&str>, platform: Option<Platform>) -> Self {
        Self {
            search: search
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .map(str::to_owned),
            platform,
            user_id: None,
            test_only: false,
        }
    }
}

/// Counts for the list header.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceStats {
    pub total: u64,
    /// Seen in the last 30 days.
    pub active: u64,
    pub with_push: u64,
    /// Test devices ([`Device::is_test`]).
    pub test: u64,
    pub by_platform: Vec<(Platform, u64)>,
}
