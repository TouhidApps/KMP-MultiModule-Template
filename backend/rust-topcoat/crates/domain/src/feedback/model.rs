use std::str::FromStr;

use app_core::{
    error::{AppError, AppResult, FieldErrors},
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{app_status::Platform, shared::Email};

pub const MIN_MESSAGE_CHARS: usize = 5;
pub const MAX_MESSAGE_CHARS: usize = 5000;
pub const MAX_NOTE_CHARS: usize = 2000;
/// Longer details about the phone are cut.
const MAX_DETAIL_CHARS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackCategory {
    Bug,
    Feature,
    Question,
    Complaint,
    Praise,
    Other,
}

impl FeedbackCategory {
    pub const ALL: [Self; 6] = [
        Self::Bug,
        Self::Feature,
        Self::Question,
        Self::Complaint,
        Self::Praise,
        Self::Other,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bug => "bug",
            Self::Feature => "feature",
            Self::Question => "question",
            Self::Complaint => "complaint",
            Self::Praise => "praise",
            Self::Other => "other",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Bug => "Bug",
            Self::Feature => "Feature request",
            Self::Question => "Question",
            Self::Complaint => "Complaint",
            Self::Praise => "Praise",
            Self::Other => "Other",
        }
    }
}

impl FromStr for FeedbackCategory {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|category| category.as_str() == value)
            .ok_or_else(|| AppError::field("category", "Choose a category."))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackStatus {
    New,
    InProgress,
    Resolved,
    /// Spam, a duplicate, or nothing to do.
    Dismissed,
}

impl FeedbackStatus {
    pub const ALL: [Self; 4] = [Self::New, Self::InProgress, Self::Resolved, Self::Dismissed];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::InProgress => "in_progress",
            Self::Resolved => "resolved",
            Self::Dismissed => "dismissed",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::InProgress => "In progress",
            Self::Resolved => "Resolved",
            Self::Dismissed => "Dismissed",
        }
    }
}

impl FromStr for FeedbackStatus {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
            .ok_or_else(|| AppError::field("status", "Unknown status."))
    }
}

/// Where it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackSource {
    App,
    Website,
}

impl FeedbackSource {
    pub const ALL: [Self; 2] = [Self::App, Self::Website];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Website => "website",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::App => "App",
            Self::Website => "Website",
        }
    }
}

impl FromStr for FeedbackSource {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|source| source.as_str() == value)
            .ok_or_else(|| AppError::field("source", "Unknown source."))
    }
}

/// The phone and app version it was sent from, as the app said at the time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedbackDevice {
    pub platform: Option<Platform>,
    pub app_version: Option<String>,
    pub build: Option<u32>,
    pub os_version: Option<String>,
    pub model: Option<String>,
    pub locale: Option<String>,
}

impl FeedbackDevice {
    /// Trims and cuts the texts. Odd details never refuse someone's feedback.
    fn cleaned(self) -> Self {
        let clean = |value: Option<String>| {
            value
                .map(|value| {
                    value
                        .chars()
                        .filter(|character| !character.is_control())
                        .collect::<String>()
                        .trim()
                        .chars()
                        .take(MAX_DETAIL_CHARS)
                        .collect::<String>()
                })
                .filter(|value| !value.is_empty())
        };
        Self {
            platform: self.platform,
            app_version: clean(self.app_version),
            // Stored as a 32-bit signed number.
            build: self.build.filter(|build| i32::try_from(*build).is_ok()),
            os_version: clean(self.os_version),
            model: clean(self.model),
            locale: clean(self.locale),
        }
    }

    /// "Pixel 9 · Android 15 · 1.2.0 (12)"; empty when nothing is known.
    #[must_use]
    pub fn summary(&self) -> String {
        let system = [
            self.platform.map(Platform::label),
            self.os_version.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        let app = match (&self.app_version, self.build) {
            (Some(version), Some(build)) => format!("{version} ({build})"),
            (Some(version), None) => version.clone(),
            (None, Some(build)) => format!("build {build}"),
            (None, None) => String::new(),
        };
        [self.model.clone().unwrap_or_default(), system, app]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feedback {
    pub id: Uuid,
    pub source: FeedbackSource,
    pub category: FeedbackCategory,
    pub status: FeedbackStatus,
    pub message: String,
    /// Where the sender wants the answer, if they said.
    pub reply_email: Option<String>,
    /// Sent while signed in; stays `true` when the account is deleted.
    pub from_account: bool,
    pub user_id: Option<Uuid>,
    /// The account's email now.
    pub user_email: Option<String>,
    pub installation_id: Option<Uuid>,
    pub device: FeedbackDevice,
    /// A private file.
    pub screenshot_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub status_changed_at: Option<DateTime<Utc>>,
    /// The admin's email.
    pub status_changed_by: Option<String>,
}

impl Feedback {
    /// The address to answer to: the one given, else the account's.
    #[must_use]
    pub fn answer_to(&self) -> Option<&str> {
        self.reply_email.as_deref().or(self.user_email.as_deref())
    }
}

impl Keyed for Feedback {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// A private note by an admin. Never shown to the sender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackNote {
    pub id: Uuid,
    /// The admin's email when it was written.
    pub author: String,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedbackFilter {
    pub status: Option<FeedbackStatus>,
    pub category: Option<FeedbackCategory>,
    /// In the message, the emails, the phone model, the app version and the
    /// notes.
    pub search: Option<String>,
}

/// Who sends it, from the request and never from the form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sender {
    pub user_id: Option<Uuid>,
    pub installation_id: Option<Uuid>,
    /// The client's address; only used for the limit, not stored.
    pub address: Option<String>,
}

/// The form, as sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedbackInput {
    /// One of [`FeedbackCategory::ALL`].
    pub category: String,
    pub message: String,
    /// Where to answer; optional in the app.
    pub email: String,
    pub device: FeedbackDevice,
}

/// A picture sent along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    pub original_name: String,
    pub bytes: Vec<u8>,
}

/// A checked [`FeedbackInput`].
pub(super) struct ValidFeedback {
    pub category: FeedbackCategory,
    pub message: String,
    pub reply_email: Option<String>,
    pub device: FeedbackDevice,
}

impl FeedbackInput {
    /// Every problem at once. The website's form needs an email: without one
    /// there is no way to answer.
    pub(super) fn validate(self, source: FeedbackSource) -> AppResult<ValidFeedback> {
        let mut errors = FieldErrors::new();
        let mut collect = |error: AppError| {
            if let AppError::Validation(fields) = error {
                errors.extend(fields);
            }
        };
        let category = self
            .category
            .trim()
            .parse::<FeedbackCategory>()
            .map_err(&mut collect)
            .ok();
        let reply_email = match self.email.trim() {
            "" => {
                if source == FeedbackSource::Website {
                    collect(AppError::field("email", "Enter your email address."));
                }
                None
            }
            email => Email::parse(email)
                .map_err(&mut collect)
                .ok()
                .map(|email| email.as_str().to_owned()),
        };
        let message = clean_text(&self.message);
        let length = message.chars().count();
        if length < MIN_MESSAGE_CHARS {
            collect(AppError::field("message", "Write a little more."));
        } else if length > MAX_MESSAGE_CHARS {
            collect(AppError::field(
                "message",
                &format!("Use at most {MAX_MESSAGE_CHARS} characters."),
            ));
        }
        match category {
            Some(category) if errors.is_empty() => Ok(ValidFeedback {
                category,
                message,
                reply_email,
                device: self.device.cleaned(),
            }),
            _ => Err(AppError::Validation(errors)),
        }
    }
}

/// Trims, uses `\n` line ends and drops other control characters, which
/// PostgreSQL text can't always hold.
pub(super) fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
        .collect::<String>()
        .trim()
        .to_owned()
}
