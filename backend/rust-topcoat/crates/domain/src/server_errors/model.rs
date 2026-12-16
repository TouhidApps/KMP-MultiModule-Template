use std::str::FromStr;

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::shared::{ErrorStatus, masked_text, sha256, without_numbers};

/// Newest samples kept per group.
pub const MAX_SAMPLES: usize = 20;
const MAX_MESSAGE_CHARS: usize = 1_000;
const MAX_CONTEXT_CHARS: usize = 2_000;
const MAX_BACKTRACE_CHARS: usize = 8_000;
const MAX_NAME_CHARS: usize = 300;

/// What the server was doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ServerErrorSource {
    /// Answering a request.
    Request,
    /// Running a background job.
    Job,
    /// Anything else: starting, sending an email in the background.
    #[default]
    Server,
}

impl ServerErrorSource {
    pub const ALL: [Self; 3] = [Self::Request, Self::Job, Self::Server];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::Job => "job",
            Self::Server => "server",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Request => "Request",
            Self::Job => "Background job",
            Self::Server => "Server",
        }
    }
}

impl FromStr for ServerErrorSource {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|source| source.as_str() == value)
            .ok_or_else(|| AppError::field("source", "Unknown source."))
    }
}

/// One error as the log had it.
#[derive(Debug, Clone, Default)]
pub struct CapturedError {
    pub occurred_at: DateTime<Utc>,
    pub source: ServerErrorSource,
    /// The route (`GET /admin/users/{user_id}`, never the real address) or
    /// the kind of job.
    pub place: Option<String>,
    pub request_id: Option<Uuid>,
    /// The text of the log line: "request failed".
    pub event: String,
    /// What broke, when the line has an `error` field.
    pub error: Option<String>,
    /// Source file, or the module when there is none.
    pub file: String,
    pub line: Option<u32>,
    /// The other fields of the line, as `name=value` lines.
    pub context: String,
    pub panic: bool,
    pub backtrace: Option<String>,
}

/// One error, masked and cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerErrorReport {
    /// The group it belongs to.
    pub fingerprint: [u8; 32],
    pub occurred_at: DateTime<Utc>,
    pub source: ServerErrorSource,
    pub place: Option<String>,
    pub request_id: Option<Uuid>,
    /// What broke.
    pub message: String,
    /// The text of the log line, when [`Self::message`] says more.
    pub event: Option<String>,
    /// `crates/web/src/http/error.rs:22`.
    pub location: String,
    pub context: Option<String>,
    pub panic: bool,
    pub backtrace: Option<String>,
}

impl CapturedError {
    #[must_use]
    pub fn clean(self) -> ServerErrorReport {
        let event = masked_text(&self.event, MAX_MESSAGE_CHARS);
        let error = self
            .error
            .as_deref()
            .and_then(|error| masked_text(error, MAX_MESSAGE_CHARS));
        let (message, event) = match (error, event) {
            (Some(error), event) => (error, event),
            (None, Some(event)) => (event, None),
            (None, None) => ("Error without a message".to_owned(), None),
        };
        // Written in the code, not by a user: masking would only hide
        // `/users/…` in them. An absolute path names who built the server.
        let cut = |text: &str| text.chars().take(MAX_NAME_CHARS).collect::<String>();
        let place = self.place.as_deref().map(cut);
        let file = if self.file.starts_with(['/', '\\']) || self.file.contains(':') {
            masked_text(&self.file, MAX_NAME_CHARS).unwrap_or_default()
        } else {
            cut(&self.file)
        };
        // The line is left out: it moves with every change to the file.
        let fingerprint = sha256(&[
            self.source.as_str(),
            place.as_deref().unwrap_or_default(),
            &file,
            event.as_deref().unwrap_or_default(),
            &without_numbers(&message),
        ]);
        ServerErrorReport {
            fingerprint,
            occurred_at: self.occurred_at,
            source: self.source,
            place,
            request_id: self.request_id,
            message,
            event,
            location: match self.line {
                Some(line) => format!("{file}:{line}"),
                None => file,
            },
            context: masked_text(&self.context, MAX_CONTEXT_CHARS),
            panic: self.panic,
            backtrace: self
                .backtrace
                .as_deref()
                .and_then(|backtrace| masked_text(backtrace, MAX_BACKTRACE_CHARS)),
        }
    }
}

/// Every report of one error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerErrorGroup {
    pub id: Uuid,
    pub status: ErrorStatus,
    pub source: ServerErrorSource,
    pub place: Option<String>,
    /// Of the latest report, like the next two.
    pub message: String,
    pub event: Option<String>,
    pub location: String,
    pub panic: bool,
    pub total: u64,
    /// In the last 24 hours.
    pub recent: u64,
    pub first_seen_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub status_changed_at: Option<DateTime<Utc>>,
    /// The admin's email; `None` after it opened again by itself.
    pub status_changed_by: Option<String>,
}

impl ServerErrorGroup {
    /// The first line of the message, at most `max` characters.
    #[must_use]
    pub fn title(&self, max: usize) -> String {
        let line = self.message.lines().next().unwrap_or_default();
        if line.chars().count() <= max {
            return line.to_owned();
        }
        let cut: String = line.chars().take(max).collect();
        format!("{}…", cut.trim_end())
    }
}

impl Keyed for ServerErrorGroup {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.last_seen_at,
            id: self.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerErrorSample {
    pub id: Uuid,
    pub occurred_at: DateTime<Utc>,
    pub request_id: Option<Uuid>,
    pub message: String,
    pub location: String,
    pub context: Option<String>,
    pub backtrace: Option<String>,
}

/// The numbers above the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ServerErrorTotals {
    /// Errors since the given time.
    pub errors: u64,
    /// Groups first seen since then.
    pub new_groups: u64,
    /// Groups per status, in [`ErrorStatus::ALL`] order.
    pub by_status: [u64; 3],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerErrorFilter {
    pub status: Option<ErrorStatus>,
    pub source: Option<ServerErrorSource>,
    /// In the message, log line, place or location.
    pub search: Option<String>,
    /// Errors with a kept sample of this request.
    pub request_id: Option<Uuid>,
}

impl ServerErrorFilter {
    /// What was typed in the search box: a whole request ID finds its
    /// errors in every status, anything else is searched as text.
    #[must_use]
    pub fn searching(self, text: &str) -> Self {
        let text = text.trim();
        match Uuid::parse_str(text) {
            Ok(id) => Self {
                request_id: Some(id),
                status: None,
                ..self
            },
            Err(_) => Self {
                search: (!text.is_empty()).then(|| text.to_owned()),
                ..self
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured(error: &str, place: &str) -> CapturedError {
        CapturedError {
            source: ServerErrorSource::Request,
            place: Some(place.into()),
            event: "request failed".into(),
            error: Some(error.into()),
            file: "crates/web/src/http/error.rs".into(),
            line: Some(22),
            ..CapturedError::default()
        }
    }

    #[test]
    fn the_same_error_is_one_group_in_every_build() {
        let of = |captured: CapturedError| captured.clean().fingerprint;
        let first = of(captured("no row 12", "GET /a/{id}"));
        let newer = CapturedError {
            line: Some(40),
            ..captured("no row 99", "GET /a/{id}")
        };

        assert_eq!(first, of(newer));
        assert_ne!(first, of(captured("no row 12", "GET /b")));
        assert_ne!(first, of(captured("no table 12", "GET /a/{id}")));
    }

    #[test]
    fn reports_are_masked_and_cut() {
        let report = CapturedError {
            context: "to=ada@example.com\npassword=hunter2".into(),
            backtrace: Some("x".repeat(9_000)),
            ..captured("duplicate ada@example.com", "POST /x")
        }
        .clean();

        assert_eq!(report.message, "duplicate ***@***");
        assert_eq!(report.event.as_deref(), Some("request failed"));
        assert_eq!(report.location, "crates/web/src/http/error.rs:22");
        assert_eq!(report.context.as_deref(), Some("to=***@***\npassword=***"));
        assert_eq!(report.backtrace.unwrap().len(), MAX_BACKTRACE_CHARS);
    }

    #[test]
    fn routes_and_source_files_stay_readable() {
        let of = |file: &str| {
            CapturedError {
                file: file.into(),
                ..captured("x", "GET /admin/users/{user_id}")
            }
            .clean()
        };
        let own = of("crates/domain/src/users/service.rs");
        assert_eq!(own.place.as_deref(), Some("GET /admin/users/{user_id}"));
        assert_eq!(own.location, "crates/domain/src/users/service.rs:22");
        let library = of("/Users/ada/.cargo/lib.rs");
        assert_eq!(library.location, "/Users/***/.cargo/lib.rs:22");
    }

    #[test]
    fn without_an_error_field_the_log_line_is_the_message() {
        let report = CapturedError {
            error: None,
            ..captured("", "GET /")
        }
        .clean();
        assert_eq!(report.message, "request failed");
        assert_eq!(report.event, None);
        assert_eq!(
            CapturedError::default().clean().message,
            "Error without a message"
        );
    }

    #[test]
    fn a_pasted_request_id_is_not_searched_as_text() {
        let id = Uuid::from_u128(7);
        let open = || ServerErrorFilter {
            status: Some(ErrorStatus::Open),
            ..ServerErrorFilter::default()
        };
        let by_id = open().searching(&format!(" {id} "));
        assert_eq!((by_id.request_id, by_id.status), (Some(id), None));
        assert_eq!(by_id.search, None);
        let by_text = open().searching("timeout");
        assert_eq!(by_text.search.as_deref(), Some("timeout"));
        assert_eq!(by_text.status, Some(ErrorStatus::Open));
    }
}
