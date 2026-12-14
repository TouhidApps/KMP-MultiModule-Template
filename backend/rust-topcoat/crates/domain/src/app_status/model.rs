use std::{fmt, str::FromStr};

use app_core::error::{AppError, AppResult, Validator};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Platform {
    Android,
    Ios,
    Desktop,
    Web,
}

impl Platform {
    pub const ALL: [Self; 4] = [Self::Android, Self::Ios, Self::Desktop, Self::Web];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Ios => "ios",
            Self::Desktop => "desktop",
            Self::Web => "web",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Android => "Android",
            Self::Ios => "iOS",
            Self::Desktop => "Desktop",
            Self::Web => "Web",
        }
    }
}

impl FromStr for Platform {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|platform| platform.as_str() == value)
            .ok_or_else(|| AppError::field("platform", "Unknown platform."))
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateType {
    None,
    Soft,
    Force,
}

impl UpdateType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Soft => "soft",
            Self::Force => "force",
        }
    }
}

/// The admin's update rules for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleasePolicy {
    pub platform: Platform,
    pub latest_version: String,
    pub latest_build: u32,
    /// Builds below this must update before they can be used.
    pub min_supported_build: u32,
    pub store_url: String,
    pub soft_update_enabled: bool,
    pub remind_after_hours: u32,
    /// Optional plain-text override for the dialog message.
    pub message: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Admin-entered values for a [`ReleasePolicy`], validated by [`Self::validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleasePolicyInput {
    pub latest_version: String,
    pub latest_build: u32,
    pub min_supported_build: u32,
    pub store_url: String,
    pub soft_update_enabled: bool,
    pub remind_after_hours: u32,
    pub message: Option<String>,
}

pub(crate) const MAX_MESSAGE_CHARS: usize = 300;
const MAX_REMIND_AFTER_HOURS: u32 = 24 * 30;

impl ReleasePolicyInput {
    pub fn validate(&self) -> AppResult<()> {
        let mut rules = Validator::new();
        rules
            .check(
                !self.latest_version.trim().is_empty(),
                "latest_version",
                "Version is required.",
            )
            .check(
                self.latest_build > 0,
                "latest_build",
                "Build must be greater than 0.",
            )
            .check(
                self.min_supported_build <= self.latest_build,
                "min_supported_build",
                "Minimum supported build cannot be above the latest build.",
            )
            .check(
                self.store_url.starts_with("https://"),
                "store_url",
                "Store URL must start with https://.",
            )
            .check(
                self.remind_after_hours <= MAX_REMIND_AFTER_HOURS,
                "remind_after_hours",
                "Reminder must be 30 days or less.",
            )
            .check(
                message_fits(self.message.as_deref()),
                "message",
                "Message must be 300 characters or less.",
            );
        rules.finish()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Maintenance {
    pub enabled: bool,
    pub message: Option<String>,
    /// When maintenance was last switched on; the app shows it as `startsAt`.
    pub started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaintenanceInput {
    pub enabled: bool,
    pub message: Option<String>,
}

impl MaintenanceInput {
    pub fn validate(&self) -> AppResult<()> {
        let mut rules = Validator::new();
        rules.check(
            message_fits(self.message.as_deref()),
            "message",
            "Message must be 300 characters or less.",
        );
        rules.finish()
    }
}

fn message_fits(message: Option<&str>) -> bool {
    message.is_none_or(|text| text.chars().count() <= MAX_MESSAGE_CHARS)
}

/// What one app install should show, as returned by `GET /api/v1/app/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppStatus {
    pub update_type: UpdateType,
    pub policy: Option<ReleasePolicy>,
    /// `Some` only while maintenance is active.
    pub maintenance: Option<Maintenance>,
    pub server_time: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_input() -> ReleasePolicyInput {
        ReleasePolicyInput {
            latest_version: "1.2.0".into(),
            latest_build: 15,
            min_supported_build: 10,
            store_url: "https://play.google.com/store/apps/details?id=com.example".into(),
            soft_update_enabled: true,
            remind_after_hours: 24,
            message: None,
        }
    }

    #[test]
    fn accepts_a_valid_policy() {
        assert!(valid_input().validate().is_ok());
    }

    #[test]
    fn rejects_min_build_above_latest_and_plain_http() {
        let input = ReleasePolicyInput {
            min_supported_build: 20,
            store_url: "http://example.com".into(),
            ..valid_input()
        };
        let Err(AppError::Validation(fields)) = input.validate() else {
            panic!("expected validation errors");
        };
        assert!(fields.contains_key("min_supported_build"));
        assert!(fields.contains_key("store_url"));
    }

    #[test]
    fn rejects_overlong_maintenance_message() {
        let input = MaintenanceInput {
            enabled: true,
            message: Some("x".repeat(MAX_MESSAGE_CHARS + 1)),
        };
        assert!(input.validate().is_err());
    }
}
