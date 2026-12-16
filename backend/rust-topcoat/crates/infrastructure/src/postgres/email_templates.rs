//! The email texts admins changed.

use app_core::{error::AppResult, locale::Localized};
use app_domain::emails::{EmailTemplateRepository, SavedEmail};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgEmailTemplateRepository {
    pool: PgPool,
}

impl PgEmailTemplateRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! emails {
    ($rest:literal) => {
        concat!(
            "SELECT key, subject, body, enabled, revision, updated_at, updated_by
             FROM email_templates ",
            $rest
        )
    };
}

#[derive(FromRow)]
struct EmailRow {
    key: String,
    subject: Option<Json<Localized>>,
    body: Option<Json<Localized>>,
    enabled: bool,
    revision: i32,
    updated_at: DateTime<Utc>,
    updated_by: Option<Uuid>,
}

impl EmailRow {
    fn into_saved(self) -> AppResult<SavedEmail> {
        Ok(SavedEmail {
            key: self.key,
            text: self
                .subject
                .zip(self.body)
                .map(|(subject, body)| (subject.0, body.0)),
            enabled: self.enabled,
            revision: to_u32(self.revision, "revision")?,
            updated_at: self.updated_at,
            updated_by: self.updated_by,
        })
    }
}

#[async_trait]
impl EmailTemplateRepository for PgEmailTemplateRepository {
    async fn all(&self) -> AppResult<Vec<SavedEmail>> {
        let rows: Vec<EmailRow> = sqlx::query_as(emails!("ORDER BY key"))
            .fetch_all(&self.pool)
            .await
            .map_err(db_error)?;
        rows.into_iter().map(EmailRow::into_saved).collect()
    }

    async fn get(&self, key: &str) -> AppResult<Option<SavedEmail>> {
        let row: Option<EmailRow> = sqlx::query_as(emails!("WHERE key = $1"))
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(EmailRow::into_saved).transpose()
    }

    async fn save(&self, email: &SavedEmail) -> AppResult<bool> {
        let saved = sqlx::query(
            "INSERT INTO email_templates AS t
                 (key, subject, body, enabled, revision, updated_at, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (key) DO UPDATE SET subject = excluded.subject, body = excluded.body,
                 enabled = excluded.enabled, revision = excluded.revision,
                 updated_at = excluded.updated_at, updated_by = excluded.updated_by
             WHERE t.revision = excluded.revision - 1",
        )
        .bind(&email.key)
        .bind(email.text.as_ref().map(|(subject, _)| Json(subject)))
        .bind(email.text.as_ref().map(|(_, body)| Json(body)))
        .bind(email.enabled)
        .bind(to_i32(email.revision, "revision")?)
        .bind(email.updated_at)
        .bind(email.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(saved.rows_affected() == 1)
    }
}
