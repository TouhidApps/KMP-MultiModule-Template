//! The list of backups.

use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use app_domain::backups::{Backup, BackupRepository, BackupState};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgBackupRepository {
    pool: PgPool,
}

impl PgBackupRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct BackupRow {
    id: Uuid,
    storage_key: String,
    status: String,
    started_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
    size_bytes: Option<i64>,
    reason: Option<String>,
}

impl BackupRow {
    fn into_backup(self) -> AppResult<Backup> {
        let state = match (self.status.as_str(), self.finished_at) {
            ("running", _) => BackupState::Running,
            ("done", Some(finished_at)) => BackupState::Done {
                finished_at,
                size_bytes: self.size_bytes.unwrap_or_default().unsigned_abs(),
            },
            ("failed", Some(finished_at)) => BackupState::Failed {
                finished_at,
                reason: self.reason.unwrap_or_default(),
            },
            (other, _) => return Err(AppError::internal(format!("backup status `{other}`"))),
        };
        Ok(Backup {
            id: self.id,
            key: self.storage_key,
            started_at: self.started_at,
            state,
        })
    }
}

fn backups(rows: Vec<BackupRow>) -> AppResult<Vec<Backup>> {
    rows.into_iter().map(BackupRow::into_backup).collect()
}

#[async_trait]
impl BackupRepository for PgBackupRepository {
    async fn insert(&self, backup: &Backup) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO backups (id, storage_key, status, started_at) \
             VALUES ($1, $2, 'running', $3)",
        )
        .bind(backup.id)
        .bind(&backup.key)
        .bind(backup.started_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        self.set_state(backup.id, &backup.state).await
    }

    async fn set_state(&self, id: Uuid, state: &BackupState) -> AppResult<()> {
        let (status, finished_at, size, reason) = match state {
            BackupState::Running => ("running", None, None, None),
            BackupState::Done {
                finished_at,
                size_bytes,
            } => (
                "done",
                Some(finished_at),
                Some(i64::try_from(*size_bytes).unwrap_or(i64::MAX)),
                None,
            ),
            BackupState::Failed {
                finished_at,
                reason,
            } => ("failed", Some(finished_at), None, Some(reason)),
        };
        sqlx::query(
            "UPDATE backups SET status = $2, finished_at = $3, size_bytes = $4, reason = $5 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(status)
        .bind(finished_at)
        .bind(size)
        .bind(reason)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn find(&self, id: Uuid) -> AppResult<Option<Backup>> {
        let row: Option<BackupRow> = sqlx::query_as("SELECT * FROM backups WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(BackupRow::into_backup).transpose()
    }

    async fn list(&self, page: &PageRequest) -> AppResult<Page<Backup>> {
        let rows: Vec<BackupRow> = sqlx::query_as(
            "SELECT * FROM backups \
             WHERE ($1::timestamptz IS NULL OR (started_at, id) < ($1, $2)) \
             ORDER BY started_at DESC, id DESC LIMIT $3",
        )
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(Page::from_rows(backups(rows)?, page))
    }

    async fn fail_unfinished(
        &self,
        before: DateTime<Utc>,
        now: DateTime<Utc>,
        reason: &str,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE backups SET status = 'failed', finished_at = $2, reason = $3 \
             WHERE status = 'running' AND started_at < $1",
        )
        .bind(before)
        .bind(now)
        .bind(reason)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn expired(&self, before: DateTime<Utc>) -> AppResult<Vec<Backup>> {
        let rows: Vec<BackupRow> = sqlx::query_as(
            "SELECT * FROM backups \
             WHERE status <> 'running' AND started_at < $1 \
               AND id IS DISTINCT FROM (SELECT id FROM backups WHERE status = 'done' \
                                        ORDER BY started_at DESC, id DESC LIMIT 1) \
             ORDER BY started_at",
        )
        .bind(before)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        backups(rows)
    }

    async fn delete(&self, id: Uuid) -> AppResult<()> {
        sqlx::query("DELETE FROM backups WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }
}
