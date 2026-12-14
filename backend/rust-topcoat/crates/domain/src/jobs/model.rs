use std::{collections::BTreeMap, str::FromStr, sync::Arc};

use app_core::pagination::{Cursor, Keyed};
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use croner::Cron;
use uuid::Uuid;

/// Where a job is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JobStatus {
    /// Waiting for `run_at` (new, or a retry after a failure).
    Queued,
    /// Claimed by a worker until `locked_until`.
    Running,
    Succeeded,
    /// Failed on every attempt, or failed permanently. Can be retried by hand.
    Dead,
    /// Cancelled by an admin before it ran.
    Cancelled,
}

impl JobStatus {
    pub const ALL: [Self; 5] = [
        Self::Queued,
        Self::Running,
        Self::Succeeded,
        Self::Dead,
        Self::Cancelled,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Dead => "dead",
            Self::Cancelled => "cancelled",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Running",
            Self::Succeeded => "Succeeded",
            Self::Dead => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == raw)
    }
}

/// A kind of job a module can run. Declared as a `const` in the module, listed
/// in its `MODULE.jobs`, and given a [`JobHandler`] in the composition root.
#[derive(Debug, Clone, Copy)]
pub struct JobDef {
    /// `<module>.<name>`. Never rename while jobs of this kind may be queued.
    pub kind: &'static str,
    pub label: &'static str,
    /// Runs before giving up (the first run counts).
    pub max_attempts: i32,
}

/// A recurring job. Listed in the module's `MODULE.schedules`.
#[derive(Debug, Clone, Copy)]
pub struct ScheduleDef {
    /// The [`JobDef::kind`] to enqueue.
    pub kind: &'static str,
    /// Five fields, UTC: minute hour day-of-month month day-of-week
    /// (`15 3 * * *` = every day at 03:15 UTC).
    pub cron: &'static str,
}

impl ScheduleDef {
    /// # Panics
    ///
    /// Panics on an invalid pattern: a programming error that the registry
    /// test catches.
    #[must_use]
    pub fn parsed(&self) -> Cron {
        Cron::from_str(self.cron)
            .unwrap_or_else(|error| panic!("schedule `{}`: {error}", self.kind))
    }

    /// The first run strictly after `after`.
    #[must_use]
    pub fn next_after(&self, after: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.parsed().find_next_occurrence(&after, false).ok()
    }

    /// "At 03:15", for the admin page.
    #[must_use]
    pub fn describe(&self) -> String {
        self.parsed().describe().trim_end_matches('.').to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: Uuid,
    pub kind: String,
    pub payload: serde_json::Value,
    pub status: JobStatus,
    /// Runs started so far.
    pub attempts: i32,
    pub max_attempts: i32,
    /// Not before this time.
    pub run_at: DateTime<Utc>,
    /// While running: when another worker may take the job over.
    pub locked_until: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    /// Stops the same job being queued twice while one is waiting or running.
    pub unique_key: Option<String>,
    pub created_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

impl Keyed for Job {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// What the admin list shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobFilter {
    pub status: Option<JobStatus>,
    pub kind: Option<String>,
}

/// A schedule's stored state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleState {
    pub kind: String,
    pub enabled: bool,
    pub next_run_at: DateTime<Utc>,
    pub last_run_at: Option<DateTime<Utc>>,
}

/// Why a run failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobFailure {
    pub message: String,
    /// `false` for errors that another try cannot fix (bad payload).
    pub retry: bool,
}

impl JobFailure {
    pub fn retry(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retry: true,
        }
    }

    pub fn permanent(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retry: false,
        }
    }
}

impl From<app_core::error::AppError> for JobFailure {
    fn from(error: app_core::error::AppError) -> Self {
        Self::retry(error.to_string())
    }
}

/// Runs one kind of job. Must be safe to run twice for the same job: a
/// worker that dies after finishing but before recording it lets another
/// worker run the job again.
#[async_trait]
pub trait JobHandler: Send + Sync {
    async fn run(&self, job: &Job) -> Result<(), JobFailure>;
}

/// Handlers by kind, built in the composition root.
#[derive(Clone, Default)]
pub struct JobHandlers(BTreeMap<&'static str, Arc<dyn JobHandler>>);

impl JobHandlers {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with(mut self, kind: &'static str, handler: Arc<dyn JobHandler>) -> Self {
        self.0.insert(kind, handler);
        self
    }

    #[must_use]
    pub fn get(&self, kind: &str) -> Option<&Arc<dyn JobHandler>> {
        self.0.get(kind)
    }

    pub fn kinds(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.0.keys().copied()
    }
}

/// Every declared job and schedule.
#[derive(Debug, Clone, Default)]
pub struct JobCatalog {
    pub jobs: Vec<JobDef>,
    pub schedules: Vec<ScheduleDef>,
}

impl JobCatalog {
    #[must_use]
    pub fn job(&self, kind: &str) -> Option<&JobDef> {
        self.jobs.iter().find(|def| def.kind == kind)
    }

    #[must_use]
    pub fn schedule(&self, kind: &str) -> Option<&ScheduleDef> {
        self.schedules.iter().find(|def| def.kind == kind)
    }

    /// "Cleanup", or the kind itself for jobs no longer declared.
    #[must_use]
    pub fn label<'a>(&'a self, kind: &'a str) -> &'a str {
        self.job(kind).map_or(kind, |def| def.label)
    }
}

/// How long a claimed job is reserved. A worker that has not finished by then
/// is presumed dead and another worker takes over, so a handler must finish
/// well within it (the worker stops it at [`JOB_TIMEOUT_SECONDS`]).
pub const LEASE_SECONDS: i64 = 10 * 60;
/// The worker cancels a run that takes longer than this.
pub const JOB_TIMEOUT_SECONDS: i64 = 9 * 60;

/// Wait before retry `attempt` (1-based): 30 s, 1 min, 2 min, ... at most 1 h.
#[must_use]
pub fn retry_delay(attempt: i32) -> Duration {
    let exponent = u32::try_from(attempt.saturating_sub(1))
        .unwrap_or(0)
        .min(12);
    Duration::seconds((30_i64 << exponent).min(60 * 60))
}

/// Longest error text kept.
pub const MAX_ERROR_CHARS: usize = 2000;

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn retries_back_off_exponentially_up_to_an_hour() {
        let delays: Vec<i64> = (1..=9).map(|n| retry_delay(n).num_seconds()).collect();

        assert_eq!(delays, [30, 60, 120, 240, 480, 960, 1920, 3600, 3600]);
        assert_eq!(retry_delay(0).num_seconds(), 30);
        assert_eq!(retry_delay(i32::MAX).num_seconds(), 3600);
    }

    #[test]
    fn schedules_find_their_next_run_in_utc() {
        let daily = ScheduleDef {
            kind: "jobs.cleanup",
            cron: "15 3 * * *",
        };
        let at = Utc.with_ymd_and_hms(2026, 12, 15, 3, 15, 0).unwrap();

        assert_eq!(
            daily.next_after(at),
            Some(Utc.with_ymd_and_hms(2026, 12, 16, 3, 15, 0).unwrap()),
            "strictly after"
        );
        assert_eq!(daily.next_after(at - Duration::minutes(1)), Some(at));
        assert_ne!(daily.describe(), "");
        assert!(
            !daily.describe().ends_with('.'),
            "the page adds (UTC) after it"
        );
    }

    #[test]
    fn statuses_round_trip() {
        for status in JobStatus::ALL {
            assert_eq!(JobStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(JobStatus::parse("other"), None);
    }
}
