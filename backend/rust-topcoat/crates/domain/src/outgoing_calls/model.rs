use std::{collections::BTreeMap, str::FromStr};

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::shared::{hour_of, masked_text};

const MAX_ERROR_CHARS: usize = 500;

/// Who is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Firebase,
    Email,
    Google,
    Apple,
    Storage,
}

impl Provider {
    pub const ALL: [Self; 5] = [
        Self::Firebase,
        Self::Email,
        Self::Google,
        Self::Apple,
        Self::Storage,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Firebase => "firebase",
            Self::Email => "email",
            Self::Google => "google",
            Self::Apple => "apple",
            Self::Storage => "storage",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Firebase => "Firebase",
            Self::Email => "Email server",
            Self::Google => "Google sign-in",
            Self::Apple => "Apple sign-in",
            Self::Storage => "File storage",
        }
    }

    /// Its operations.
    pub fn operations(self) -> impl Iterator<Item = Operation> {
        Operation::ALL
            .into_iter()
            .filter(move |operation| operation.provider() == self)
    }
}

impl FromStr for Provider {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == value)
            .ok_or_else(|| AppError::field("provider", "Unknown service."))
    }
}

/// What is asked of them. Adding a call to another service starts here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Operation {
    PushSignIn,
    PushSend,
    EmailSend,
    GoogleKeys,
    AppleKeys,
    FileWrite,
    FileRead,
    FileDelete,
}

impl Operation {
    pub const ALL: [Self; 8] = [
        Self::PushSignIn,
        Self::PushSend,
        Self::EmailSend,
        Self::GoogleKeys,
        Self::AppleKeys,
        Self::FileWrite,
        Self::FileRead,
        Self::FileDelete,
    ];

    /// Stored: never rename one.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PushSignIn => "push_sign_in",
            Self::PushSend => "push_send",
            Self::EmailSend => "email_send",
            Self::GoogleKeys => "google_keys",
            Self::AppleKeys => "apple_keys",
            Self::FileWrite => "file_write",
            Self::FileRead => "file_read",
            Self::FileDelete => "file_delete",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::PushSignIn => "Sign in",
            Self::PushSend => "Send a push",
            Self::EmailSend => "Send an email",
            Self::GoogleKeys | Self::AppleKeys => "Get the public keys",
            Self::FileWrite => "Save a file",
            Self::FileRead => "Read a file",
            Self::FileDelete => "Delete a file",
        }
    }

    #[must_use]
    pub fn provider(self) -> Provider {
        match self {
            Self::PushSignIn | Self::PushSend => Provider::Firebase,
            Self::EmailSend => Provider::Email,
            Self::GoogleKeys => Provider::Google,
            Self::AppleKeys => Provider::Apple,
            Self::FileWrite | Self::FileRead | Self::FileDelete => Provider::Storage,
        }
    }

    /// One campaign sends a push to every device, and every image shown is a
    /// file read. Their successful calls are counted but not listed.
    #[must_use]
    pub fn only_counted(self) -> bool {
        matches!(self, Self::PushSend | Self::FileRead)
    }
}

impl FromStr for Operation {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|operation| operation.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown operation `{value}`")))
    }
}

/// One call, as its adapter saw it.
#[derive(Debug, Clone)]
pub struct FinishedCall {
    pub operation: Operation,
    pub started_at: DateTime<Utc>,
    pub duration_ms: u64,
    /// The HTTP status or SMTP code, when there was an answer.
    pub status: Option<u16>,
    /// `None`: it worked.
    pub error: Option<String>,
    /// The route or the kind of job that made the call.
    pub place: Option<String>,
    pub request_id: Option<Uuid>,
}

/// One call in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingCall {
    pub id: Uuid,
    pub operation: Operation,
    pub started_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub place: Option<String>,
    pub request_id: Option<Uuid>,
}

impl Keyed for OutgoingCall {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.started_at,
            id: self.id,
        }
    }
}

/// Counts of one operation over some time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallTally {
    pub calls: u64,
    pub failures: u64,
    pub total_ms: u64,
    pub slowest_ms: u64,
}

impl CallTally {
    pub fn add(&mut self, other: Self) {
        self.calls += other.calls;
        self.failures += other.failures;
        self.total_ms += other.total_ms;
        self.slowest_ms = self.slowest_ms.max(other.slowest_ms);
    }

    #[must_use]
    pub fn average_ms(self) -> u64 {
        self.total_ms.checked_div(self.calls).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallStats {
    pub operation: Operation,
    pub tally: CallTally,
}

/// Calls waiting to be saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallBatch {
    /// Per hour. Sorted, so two servers saving at once take the same order.
    pub tallies: BTreeMap<(DateTime<Utc>, Operation), CallTally>,
    /// Oldest first.
    pub calls: Vec<OutgoingCall>,
}

impl CallBatch {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tallies.is_empty()
    }

    pub(super) fn add(&mut self, call: FinishedCall) {
        let failed = call.error.is_some();
        self.tallies
            .entry((hour_of(call.started_at), call.operation))
            .or_default()
            .add(CallTally {
                calls: 1,
                failures: u64::from(failed),
                total_ms: call.duration_ms,
                slowest_ms: call.duration_ms,
            });
        if !failed && call.operation.only_counted() {
            return;
        }
        self.calls.push(OutgoingCall {
            id: Uuid::now_v7(),
            operation: call.operation,
            started_at: call.started_at,
            duration_ms: call.duration_ms,
            status: call.status,
            // Still a failure when nothing is left of the text.
            error: call.error.map(|error| {
                masked_text(&error, MAX_ERROR_CHARS).unwrap_or_else(|| "no details".into())
            }),
            place: call.place,
            request_id: call.request_id,
        });
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallFilter {
    pub provider: Option<Provider>,
    pub failed_only: bool,
    /// In the error and the place.
    pub search: Option<String>,
    pub request_id: Option<Uuid>,
}

impl CallFilter {
    /// What was typed in the search box: a whole request ID finds the calls
    /// of that request, anything else is searched as text.
    #[must_use]
    pub fn searching(self, text: &str) -> Self {
        let text = text.trim();
        match Uuid::parse_str(text) {
            Ok(id) => Self {
                request_id: Some(id),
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

    #[test]
    fn names_are_unique_and_read_back() {
        for operation in Operation::ALL {
            assert_eq!(operation.as_str().parse::<Operation>().unwrap(), operation);
        }
        for provider in Provider::ALL {
            assert_eq!(provider.as_str().parse::<Provider>().unwrap(), provider);
            assert!(provider.operations().count() > 0);
        }
    }
}
