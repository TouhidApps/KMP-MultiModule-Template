//! Feedback and its private notes.

use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::{
    app_status::Platform,
    feedback::{
        Feedback, FeedbackCategory, FeedbackDevice, FeedbackFilter, FeedbackNote,
        FeedbackRepository, FeedbackStatus,
    },
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db_error, like_pattern, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgFeedbackRepository {
    pool: PgPool,
}

impl PgFeedbackRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct FeedbackRow {
    id: Uuid,
    source: String,
    category: String,
    status: String,
    message: String,
    reply_email: Option<String>,
    from_account: bool,
    user_id: Option<Uuid>,
    user_email: Option<String>,
    installation_id: Option<Uuid>,
    platform: Option<String>,
    app_version: Option<String>,
    build: Option<i32>,
    os_version: Option<String>,
    model: Option<String>,
    locale: Option<String>,
    screenshot_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    status_changed_at: Option<DateTime<Utc>>,
    status_changed_by: Option<String>,
}

impl FeedbackRow {
    fn into_feedback(self) -> AppResult<Feedback> {
        Ok(Feedback {
            id: self.id,
            source: self.source.parse()?,
            category: self.category.parse()?,
            status: self.status.parse()?,
            message: self.message,
            reply_email: self.reply_email,
            from_account: self.from_account,
            user_id: self.user_id,
            user_email: self.user_email,
            installation_id: self.installation_id,
            device: FeedbackDevice {
                platform: self
                    .platform
                    .as_deref()
                    .map(str::parse::<Platform>)
                    .transpose()?,
                app_version: self.app_version,
                build: self.build.map(|build| to_u32(build, "build")).transpose()?,
                os_version: self.os_version,
                model: self.model,
                locale: self.locale,
            },
            screenshot_id: self.screenshot_id,
            created_at: self.created_at,
            status_changed_at: self.status_changed_at,
            status_changed_by: self.status_changed_by,
        })
    }
}

macro_rules! feedback {
    ($rest:literal) => {
        concat!(
            "SELECT f.id, f.source, f.category, f.status, f.message, f.reply_email, \
             f.from_account, f.user_id, u.email AS user_email, f.installation_id, f.platform, \
             f.app_version, f.build, f.os_version, f.model, f.locale, f.screenshot_id, \
             f.created_at, f.status_changed_at, f.status_changed_by \
             FROM feedback f LEFT JOIN app_users u ON u.id = f.user_id ",
            $rest
        )
    };
}

#[async_trait]
impl FeedbackRepository for PgFeedbackRepository {
    async fn insert(&self, feedback: &Feedback) -> AppResult<()> {
        let device = &feedback.device;
        sqlx::query(
            "INSERT INTO feedback (id, source, category, status, message, reply_email, \
                 from_account, user_id, installation_id, platform, app_version, build, \
                 os_version, model, locale, screenshot_id, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
        )
        .bind(feedback.id)
        .bind(feedback.source.as_str())
        .bind(feedback.category.as_str())
        .bind(feedback.status.as_str())
        .bind(&feedback.message)
        .bind(&feedback.reply_email)
        .bind(feedback.from_account)
        .bind(feedback.user_id)
        .bind(feedback.installation_id)
        .bind(device.platform.map(Platform::as_str))
        .bind(&device.app_version)
        .bind(
            device
                .build
                .map(|build| to_i32(build, "build"))
                .transpose()?,
        )
        .bind(&device.os_version)
        .bind(&device.model)
        .bind(&device.locale)
        .bind(feedback.screenshot_id)
        .bind(feedback.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn list(&self, filter: &FeedbackFilter, page: &PageRequest) -> AppResult<Page<Feedback>> {
        let rows: Vec<FeedbackRow> = sqlx::query_as(feedback!(
            "WHERE ($1::text IS NULL OR f.status = $1)
               AND ($2::text IS NULL OR f.category = $2)
               AND ($3::text IS NULL OR f.message ILIKE $3 OR f.reply_email ILIKE $3
                    OR u.email ILIKE $3 OR f.model ILIKE $3 OR f.app_version ILIKE $3
                    OR EXISTS (SELECT 1 FROM feedback_notes n
                               WHERE n.feedback_id = f.id AND n.body ILIKE $3))
               AND ($4::timestamptz IS NULL OR (f.created_at, f.id) < ($4, $5))
             ORDER BY f.created_at DESC, f.id DESC
             LIMIT $6"
        ))
        .bind(filter.status.map(FeedbackStatus::as_str))
        .bind(filter.category.map(FeedbackCategory::as_str))
        .bind(filter.search.as_deref().map(like_pattern))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let items = rows
            .into_iter()
            .map(FeedbackRow::into_feedback)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(items, page))
    }

    async fn counts(&self) -> AppResult<Vec<(FeedbackStatus, u64)>> {
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT status, count(*) FROM feedback GROUP BY status")
                .fetch_all(&self.pool)
                .await
                .map_err(db_error)?;
        rows.into_iter()
            .map(|(status, count)| Ok((status.parse()?, count.unsigned_abs())))
            .collect()
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Feedback>> {
        let row: Option<FeedbackRow> = sqlx::query_as(feedback!("WHERE f.id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(FeedbackRow::into_feedback).transpose()
    }

    async fn set_status(
        &self,
        id: Uuid,
        status: FeedbackStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool> {
        let changed = sqlx::query(
            "UPDATE feedback SET status = $2, status_changed_at = $3, status_changed_by = $4 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(status.as_str())
        .bind(at)
        .bind(by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(changed.rows_affected() > 0)
    }

    async fn add_note(&self, feedback_id: Uuid, note: &FeedbackNote) -> AppResult<bool> {
        let added = sqlx::query(
            "INSERT INTO feedback_notes (id, feedback_id, author, body, created_at) \
             SELECT $1, f.id, $3, $4, $5 FROM feedback f WHERE f.id = $2",
        )
        .bind(note.id)
        .bind(feedback_id)
        .bind(&note.author)
        .bind(&note.text)
        .bind(note.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(added.rows_affected() > 0)
    }

    async fn notes(&self, feedback_id: Uuid) -> AppResult<Vec<FeedbackNote>> {
        let rows: Vec<(Uuid, String, String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT id, author, body, created_at FROM feedback_notes \
             WHERE feedback_id = $1 ORDER BY created_at, id",
        )
        .bind(feedback_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(id, author, text, created_at)| FeedbackNote {
                id,
                author,
                text,
                created_at,
            })
            .collect())
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let deleted = sqlx::query("DELETE FROM feedback WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(deleted.rows_affected() > 0)
    }

    async fn orphans(&self, limit: u32) -> AppResult<Vec<Feedback>> {
        let rows: Vec<FeedbackRow> = sqlx::query_as(feedback!(
            "WHERE f.from_account AND f.user_id IS NULL ORDER BY f.id LIMIT $1"
        ))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(FeedbackRow::into_feedback).collect()
    }
}
