use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use app_domain::jobs::{Job, JobFilter, JobRepository, JobStatus, ScheduleState};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use super::db_error;

macro_rules! columns {
    () => {
        "id, kind, payload, status, attempts, max_attempts, run_at, locked_until, last_error, \
         unique_key, created_at, finished_at"
    };
}

#[derive(Debug, Clone)]
pub struct PgJobRepository {
    pool: PgPool,
}

impl PgJobRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(FromRow)]
struct JobRow {
    id: Uuid,
    kind: String,
    payload: Json<serde_json::Value>,
    status: String,
    attempts: i32,
    max_attempts: i32,
    run_at: DateTime<Utc>,
    locked_until: Option<DateTime<Utc>>,
    last_error: Option<String>,
    unique_key: Option<String>,
    created_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
}

impl TryFrom<JobRow> for Job {
    type Error = AppError;

    fn try_from(row: JobRow) -> AppResult<Self> {
        Ok(Self {
            id: row.id,
            kind: row.kind,
            payload: row.payload.0,
            status: JobStatus::parse(&row.status)
                .ok_or_else(|| AppError::Internal(format!("unknown job status {}", row.status)))?,
            attempts: row.attempts,
            max_attempts: row.max_attempts,
            run_at: row.run_at,
            locked_until: row.locked_until,
            last_error: row.last_error,
            unique_key: row.unique_key,
            created_at: row.created_at,
            finished_at: row.finished_at,
        })
    }
}

fn into_jobs(rows: Vec<JobRow>) -> AppResult<Vec<Job>> {
    rows.into_iter().map(Job::try_from).collect()
}

#[async_trait]
impl JobRepository for PgJobRepository {
    async fn insert(&self, job: &Job) -> AppResult<bool> {
        let result = sqlx::query(
            "INSERT INTO jobs (id, kind, payload, status, attempts, max_attempts, run_at, \
             locked_until, last_error, unique_key, created_at, finished_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
             ON CONFLICT (unique_key) WHERE unique_key IS NOT NULL \
                 AND status IN ('queued', 'running') DO NOTHING",
        )
        .bind(job.id)
        .bind(&job.kind)
        .bind(Json(&job.payload))
        .bind(job.status.as_str())
        .bind(job.attempts)
        .bind(job.max_attempts)
        .bind(job.run_at)
        .bind(job.locked_until)
        .bind(&job.last_error)
        .bind(&job.unique_key)
        .bind(job.created_at)
        .bind(job.finished_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn claim(
        &self,
        now: DateTime<Utc>,
        locked_until: DateTime<Utc>,
        limit: i64,
    ) -> AppResult<Vec<Job>> {
        // SKIP LOCKED: workers on other servers take other rows instead of
        // waiting, so any number of workers can poll at once.
        let rows: Vec<JobRow> = sqlx::query_as(concat!(
            "UPDATE jobs SET status = 'running', attempts = attempts + 1, locked_until = $2 \
             WHERE id IN ( \
                 SELECT id FROM jobs \
                 WHERE (status = 'queued' AND run_at <= $1) \
                    OR (status = 'running' AND locked_until <= $1) \
                 ORDER BY run_at \
                 LIMIT $3 \
                 FOR UPDATE SKIP LOCKED \
             ) RETURNING ",
            columns!()
        ))
        .bind(now)
        .bind(locked_until)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        into_jobs(rows)
    }

    async fn succeed(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query(
            "UPDATE jobs SET status = 'succeeded', locked_until = NULL, finished_at = $2 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn fail(
        &self,
        id: Uuid,
        at: DateTime<Utc>,
        error: &str,
        retry_at: Option<DateTime<Utc>>,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE jobs SET last_error = $3, locked_until = NULL, \
                 status = CASE WHEN $4::timestamptz IS NULL THEN 'dead' ELSE 'queued' END, \
                 run_at = COALESCE($4, run_at), \
                 finished_at = CASE WHEN $4::timestamptz IS NULL THEN $2 ELSE NULL END \
             WHERE id = $1",
        )
        .bind(id)
        .bind(at)
        .bind(error)
        .bind(retry_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<Job>> {
        let row: Option<JobRow> =
            sqlx::query_as(concat!("SELECT ", columns!(), " FROM jobs WHERE id = $1"))
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_error)?;
        row.map(Job::try_from).transpose()
    }

    async fn list(&self, filter: &JobFilter, page: &PageRequest) -> AppResult<Page<Job>> {
        let rows: Vec<JobRow> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM jobs \
              WHERE ($1::text IS NULL OR status = $1) \
                AND ($2::text IS NULL OR kind = $2) \
                AND ($3::timestamptz IS NULL OR (created_at, id) < ($3, $4)) \
              ORDER BY created_at DESC, id DESC \
              LIMIT $5"
        ))
        .bind(filter.status.map(JobStatus::as_str))
        .bind(&filter.kind)
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(Page::from_rows(into_jobs(rows)?, page))
    }

    async fn counts(&self) -> AppResult<Vec<(JobStatus, i64)>> {
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT status, count(*) FROM jobs GROUP BY status")
                .fetch_all(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .filter_map(|(status, count)| JobStatus::parse(&status).map(|status| (status, count)))
            .collect())
    }

    async fn requeue(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE jobs SET status = 'queued', attempts = 0, run_at = $2, finished_at = NULL \
             WHERE id = $1 AND status IN ('dead', 'cancelled')",
        )
        .bind(id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn cancel(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE jobs SET status = 'cancelled', finished_at = $2 \
             WHERE id = $1 AND status = 'queued'",
        )
        .bind(id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete_finished(&self, status: JobStatus, before: DateTime<Utc>) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM jobs WHERE status = $1 AND finished_at < $2")
            .bind(status.as_str())
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected())
    }

    async fn schedules(&self) -> AppResult<Vec<ScheduleState>> {
        let rows: Vec<(String, bool, DateTime<Utc>, Option<DateTime<Utc>>)> = sqlx::query_as(
            "SELECT kind, enabled, next_run_at, last_run_at FROM job_schedules ORDER BY kind",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(kind, enabled, next_run_at, last_run_at)| ScheduleState {
                kind,
                enabled,
                next_run_at,
                last_run_at,
            })
            .collect())
    }

    async fn ensure_schedule(&self, kind: &str, next_run_at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO job_schedules (kind, next_run_at) VALUES ($1, $2) \
             ON CONFLICT (kind) DO NOTHING",
        )
        .bind(kind)
        .bind(next_run_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn advance_schedule(
        &self,
        kind: &str,
        due: DateTime<Utc>,
        next: DateTime<Utc>,
    ) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE job_schedules SET next_run_at = $3, last_run_at = $2 \
             WHERE kind = $1 AND next_run_at = $2",
        )
        .bind(kind)
        .bind(due)
        .bind(next)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn set_schedule_enabled(
        &self,
        kind: &str,
        enabled: bool,
        next_run_at: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO job_schedules (kind, enabled, next_run_at) VALUES ($1, $2, $3) \
             ON CONFLICT (kind) DO UPDATE SET enabled = $2, next_run_at = $3",
        )
        .bind(kind)
        .bind(enabled)
        .bind(next_run_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}
