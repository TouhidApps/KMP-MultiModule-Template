use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{Job, JobFilter, JobStatus, ScheduleState};

/// The `jobs` and `job_schedules` tables.
#[async_trait]
pub trait JobRepository: Send + Sync {
    /// `false` when a waiting or running job already has `job.unique_key`.
    async fn insert(&self, job: &Job) -> AppResult<bool>;

    /// Takes up to `limit` jobs that are due (queued with `run_at <= now`, or
    /// running past `locked_until`): marks them running until `locked_until`
    /// and counts the attempt. Jobs claimed by another worker are skipped,
    /// never waited for.
    async fn claim(
        &self,
        now: DateTime<Utc>,
        locked_until: DateTime<Utc>,
        limit: i64,
    ) -> AppResult<Vec<Job>>;

    async fn succeed(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()>;

    /// Records a failed run: back to queued at `retry_at`, or dead when `None`.
    async fn fail(
        &self,
        id: Uuid,
        at: DateTime<Utc>,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> AppResult<()>;

    async fn find(&self, id: Uuid) -> AppResult<Option<Job>>;

    /// Newest first.
    async fn list(&self, filter: &JobFilter, page: &PageRequest) -> AppResult<Page<Job>>;

    async fn counts(&self) -> AppResult<Vec<(JobStatus, i64)>>;

    /// A dead or cancelled job back to queued with fresh attempts. `false`
    /// when it is not dead or cancelled.
    async fn requeue(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool>;

    /// `false` when the job is no longer queued.
    async fn cancel(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool>;

    /// Deletes jobs with `status` that finished before `before`.
    async fn delete_finished(&self, status: JobStatus, before: DateTime<Utc>) -> AppResult<u64>;

    async fn schedules(&self) -> AppResult<Vec<ScheduleState>>;

    /// Adds a schedule that is not stored yet; existing ones are untouched.
    async fn ensure_schedule(&self, kind: &str, next_run_at: DateTime<Utc>) -> AppResult<()>;

    /// Moves a schedule from `due` to `next`, only if it is still at `due`, so
    /// that one server wins when several tick at once. `true` for the winner.
    async fn advance_schedule(
        &self,
        kind: &str,
        due: DateTime<Utc>,
        next: DateTime<Utc>,
    ) -> AppResult<bool>;

    async fn set_schedule_enabled(
        &self,
        kind: &str,
        enabled: bool,
        next_run_at: DateTime<Utc>,
    ) -> AppResult<()>;
}
