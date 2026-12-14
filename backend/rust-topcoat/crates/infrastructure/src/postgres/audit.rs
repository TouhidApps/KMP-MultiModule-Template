use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::audit::{AuditAction, AuditEntry, AuditFilter, AuditRepository};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgAuditRepository {
    pool: PgPool,
}

impl PgAuditRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AuditRow {
    id: Uuid,
    actor_admin_id: Uuid,
    actor_email: String,
    action: String,
    target: Option<String>,
    created_at: DateTime<Utc>,
}

impl AuditRow {
    fn into_entry(self) -> AppResult<AuditEntry> {
        Ok(AuditEntry {
            id: self.id,
            actor_admin_id: self.actor_admin_id,
            actor_email: self.actor_email,
            action: self.action.parse()?,
            target: self.target,
            created_at: self.created_at,
        })
    }
}

#[async_trait]
impl AuditRepository for PgAuditRepository {
    async fn insert(&self, entry: &AuditEntry) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO audit_logs (id, actor_admin_id, actor_email, action, target, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(entry.id)
        .bind(entry.actor_admin_id)
        .bind(&entry.actor_email)
        .bind(entry.action.as_str())
        .bind(entry.target.as_deref())
        .bind(entry.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn list(&self, filter: &AuditFilter, page: &PageRequest) -> AppResult<Page<AuditEntry>> {
        let rows: Vec<AuditRow> = sqlx::query_as(
            "SELECT id, actor_admin_id, actor_email, action, target, created_at
             FROM audit_logs
             WHERE ($1::text IS NULL OR action = $1)
               AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3))
             ORDER BY created_at DESC, id DESC
             LIMIT $4",
        )
        .bind(filter.action.map(AuditAction::as_str))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;

        let entries = rows
            .into_iter()
            .map(AuditRow::into_entry)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(entries, page))
    }
}
