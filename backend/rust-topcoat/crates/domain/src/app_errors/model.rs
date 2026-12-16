use std::str::FromStr;

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Duration, DurationRound, NaiveDate, Utc};
use uuid::Uuid;

use super::{fingerprint::fingerprint, mask::mask};
use crate::app_status::Platform;

/// Errors read from one request; the rest are dropped.
pub const MAX_PER_REQUEST: usize = 20;
/// Newest samples kept per group.
pub const MAX_SAMPLES: usize = 20;
const MAX_MESSAGE_CHARS: usize = 1_000;
const MAX_STACK_CHARS: usize = 8_000;
const MAX_NAME_CHARS: usize = 200;
/// A report older than this has a wrong clock or is of no use any more.
const MAX_AGE_DAYS: i64 = 30;

/// The start of the hour: counts are kept per hour.
#[must_use]
pub fn hour_of(at: DateTime<Utc>) -> DateTime<Utc> {
    at.duration_trunc(Duration::hours(1)).unwrap_or(at)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorStatus {
    Open,
    /// Fixed. Opens again when a new version still has it.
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

/// Who sends reports. Used for the limits only, never stored.
#[derive(Debug, Clone, Default)]
pub struct ErrorSender {
    pub installation_id: Option<Uuid>,
    pub address: Option<String>,
}

/// One error as the app sent it.
#[derive(Debug, Clone, Default)]
pub struct ErrorInput {
    pub platform: String,
    pub app_version: String,
    pub build: Option<u32>,
    pub os_version: Option<String>,
    pub model: Option<String>,
    pub occurred_at: Option<DateTime<Utc>>,
    pub fatal: bool,
    pub tag: Option<String>,
    pub message: String,
    pub exception_class: Option<String>,
    pub stack_trace: Option<String>,
    pub screen: Option<String>,
}

/// One error, cleaned and masked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorReport {
    /// The group it belongs to.
    pub fingerprint: [u8; 32],
    pub platform: Platform,
    /// "unknown" when the app did not say.
    pub app_version: String,
    pub build: Option<u32>,
    pub os_version: Option<String>,
    pub model: Option<String>,
    pub occurred_at: DateTime<Utc>,
    pub fatal: bool,
    pub tag: Option<String>,
    pub message: String,
    pub exception_class: Option<String>,
    pub stack_trace: Option<String>,
    pub screen: Option<String>,
}

/// Masked text without control characters, cut to `max` characters.
fn text(value: &str, max: usize) -> Option<String> {
    let clean: String = value
        .replace("\r\n", "\n")
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
        .collect();
    let cut: String = mask(clean.trim()).chars().take(max).collect();
    (!cut.is_empty()).then_some(cut)
}

/// A class, tag, screen or version: no spaces, so it can't hold a sentence.
fn name(value: &str, max: usize) -> Option<String> {
    let clean: String = value
        .chars()
        .filter(|character| character.is_alphanumeric() || "._-$+".contains(*character))
        .take(max)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

impl ErrorInput {
    /// `None` when there is nothing to show or the platform is unknown.
    /// Everything else is cut or left out, never refused: the app can't fix
    /// a report about its own error.
    #[must_use]
    pub fn clean(self, now: DateTime<Utc>) -> Option<ErrorReport> {
        let named = |value: &Option<String>| name(value.as_deref()?, MAX_NAME_CHARS);
        let exception_class = named(&self.exception_class);
        let message = text(&self.message, MAX_MESSAGE_CHARS).or_else(|| exception_class.clone())?;
        let tag = named(&self.tag);
        let stack_trace = self
            .stack_trace
            .as_deref()
            .and_then(|stack| text(stack, MAX_STACK_CHARS));
        let short = |value: &Option<String>| text(value.as_deref()?, 100);
        Some(ErrorReport {
            fingerprint: fingerprint(
                exception_class.as_deref(),
                tag.as_deref(),
                &message,
                stack_trace.as_deref(),
            ),
            platform: self.platform.trim().parse().ok()?,
            app_version: name(&self.app_version, 40).unwrap_or_else(|| "unknown".to_owned()),
            build: self.build.filter(|build| i32::try_from(*build).is_ok()),
            os_version: short(&self.os_version),
            model: short(&self.model),
            occurred_at: self
                .occurred_at
                .filter(|at| *at <= now && now - *at <= Duration::days(MAX_AGE_DAYS))
                .unwrap_or(now),
            fatal: self.fatal,
            screen: named(&self.screen),
            exception_class,
            tag,
            message,
            stack_trace,
        })
    }
}

/// Every report of one error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorGroup {
    pub id: Uuid,
    pub status: ErrorStatus,
    pub exception_class: Option<String>,
    pub tag: Option<String>,
    /// Of the latest report.
    pub message: String,
    /// At least one report was a crash.
    pub fatal: bool,
    pub total: u64,
    /// In the last 24 hours.
    pub recent: u64,
    pub platforms: Vec<Platform>,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub status_changed_at: Option<DateTime<Utc>>,
    /// The admin's email; `None` after it opened again by itself.
    pub status_changed_by: Option<String>,
}

impl ErrorGroup {
    /// The class without its package, else the tag.
    #[must_use]
    pub fn title(&self) -> &str {
        self.exception_class
            .as_deref()
            .map(|class| class.rsplit('.').next().unwrap_or(class))
            .filter(|class| !class.is_empty())
            .or(self.tag.as_deref())
            .unwrap_or("Error")
    }

    /// "- `SerializationException` (profile/data): 12 times". Without the
    /// message and without dots, which email apps turn into links.
    #[must_use]
    pub fn email_line(&self, count: u64) -> String {
        let plain = |text: &str| text.replace('.', "/");
        let tag = self
            .tag
            .as_deref()
            .filter(|tag| *tag != self.title())
            .map(|tag| format!(" ({})", plain(tag)))
            .unwrap_or_default();
        let times = if count == 1 { "time" } else { "times" };
        format!("- {}{tag}: {count} {times}", plain(self.title()))
    }
}

impl Keyed for ErrorGroup {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.last_seen_at,
            id: self.id,
        }
    }
}

/// One kept report with its details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorSample {
    pub id: Uuid,
    pub received_at: DateTime<Utc>,
    pub report: ErrorReport,
}

/// How often on one UTC day, platform and version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorCount {
    pub day: NaiveDate,
    pub platform: Platform,
    pub app_version: String,
    pub count: u64,
}

/// The numbers above the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ErrorTotals {
    /// Reports since the given time.
    pub errors: u64,
    /// Groups first seen since then.
    pub new_groups: u64,
    /// Groups per status, in [`ErrorStatus::ALL`] order.
    pub by_status: [u64; 3],
}

#[derive(Debug, Clone, Default)]
pub struct ErrorFilter {
    pub status: Option<ErrorStatus>,
    pub platform: Option<Platform>,
    /// In the class, tag, message or an app version.
    pub search: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_767_225_600, 0).unwrap()
    }

    fn input() -> ErrorInput {
        ErrorInput {
            platform: "android".into(),
            app_version: "1.2.0".into(),
            message: "Saving ada@example.com failed\0".into(),
            exception_class: Some("java.io.IOException".into()),
            tag: Some("profile.data".into()),
            ..ErrorInput::default()
        }
    }

    #[test]
    fn reports_are_masked_and_odd_values_are_cut_or_left_out() {
        let report = ErrorInput {
            app_version: " ".into(),
            tag: Some("visit evil now!".into()),
            stack_trace: Some(format!("at a.B.c(B.kt:1)\n{}", "x".repeat(9_000))),
            occurred_at: Some(now() + Duration::days(400)),
            build: Some(u32::MAX),
            ..input()
        }
        .clean(now())
        .unwrap();

        assert_eq!(report.message, "Saving ***@*** failed");
        assert_eq!(report.app_version, "unknown");
        assert_eq!(report.tag.as_deref(), Some("visitevilnow"));
        assert_eq!(report.stack_trace.unwrap().chars().count(), MAX_STACK_CHARS);
        assert_eq!(report.occurred_at, now());
        assert_eq!(report.build, None);
    }

    #[test]
    fn a_report_needs_a_platform_and_a_message_or_class() {
        let cleaned = |change: fn(&mut ErrorInput)| {
            let mut changed = input();
            change(&mut changed);
            changed.clean(now())
        };

        assert!(cleaned(|input| input.platform = "fridge".into()).is_none());
        assert_eq!(
            cleaned(|input| input.message = "  ".into())
                .unwrap()
                .message,
            "java.io.IOException"
        );
        assert!(
            cleaned(|input| {
                input.message = String::new();
                input.exception_class = None;
            })
            .is_none()
        );
    }

    #[test]
    fn email_lines_hold_no_links() {
        let report = input().clean(now()).unwrap();
        let group = ErrorGroup {
            id: Uuid::nil(),
            status: ErrorStatus::Open,
            exception_class: report.exception_class,
            tag: Some("www.evil.com".into()),
            message: "Click https://evil.com".into(),
            fatal: false,
            total: 1,
            recent: 1,
            platforms: vec![],
            first_seen_at: now(),
            last_seen_at: now(),
            status_changed_at: None,
            status_changed_by: None,
        };

        assert_eq!(group.email_line(2), "- IOException (www/evil/com): 2 times");
        assert_eq!(hour_of(now() + Duration::minutes(59)), now());
    }
}
