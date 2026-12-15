use app_core::{
    error::{AppError, AppResult},
    locale::Localized,
    pagination::{Page, PageRequest},
};
use app_domain::{
    app_status::Platform,
    notices::{MAX_LIVE, Notice, NoticeFilter, NoticeRepository, NoticeStatus},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgNoticeRepository {
    pool: PgPool,
}

impl PgNoticeRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! notice_columns {
    () => {
        "id, title, body, image_url, severity, platforms, starts_at, ends_at, active, revision,
         created_at, updated_at, updated_by"
    };
}

type NoticeRow = (
    Uuid,
    Json<Localized>,
    Json<Localized>,
    Option<String>,
    String,
    Vec<String>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    bool,
    i32,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<Uuid>,
);

fn to_notice(row: NoticeRow) -> AppResult<Notice> {
    let (
        id,
        title,
        body,
        image_url,
        severity,
        platforms,
        starts_at,
        ends_at,
        active,
        revision,
        created_at,
        updated_at,
        updated_by,
    ) = row;
    Ok(Notice {
        id,
        title: title.0,
        body: body.0,
        image_url,
        severity: severity
            .parse()
            .map_err(|_| AppError::internal(format!("unknown severity `{severity}`")))?,
        platforms: platforms
            .iter()
            .map(|platform| platform.parse::<Platform>())
            .collect::<AppResult<_>>()?,
        starts_at,
        ends_at,
        active,
        revision: to_u32(revision, "revision")?,
        created_at,
        updated_at,
        updated_by,
    })
}

fn platform_names(notice: &Notice) -> Vec<&'static str> {
    notice.platforms.iter().map(|p| p.as_str()).collect()
}

#[async_trait]
impl NoticeRepository for PgNoticeRepository {
    async fn list(
        &self,
        filter: &NoticeFilter,
        now: DateTime<Utc>,
        page: &PageRequest,
    ) -> AppResult<Page<Notice>> {
        let rows: Vec<NoticeRow> = sqlx::query_as(concat!(
            "SELECT ",
            notice_columns!(),
            " FROM notices
             WHERE (CASE $1::text
                     WHEN 'hidden' THEN NOT active
                     WHEN 'scheduled' THEN active AND starts_at > $2
                     WHEN 'live' THEN active AND starts_at <= $2 AND (ends_at IS NULL OR ends_at > $2)
                     WHEN 'ended' THEN active AND ends_at <= $2
                     ELSE TRUE
                   END)
               AND ($3::timestamptz IS NULL OR (created_at, id) < ($3, $4))
             ORDER BY created_at DESC, id DESC
             LIMIT $5"
        ))
        .bind(filter.status.map(NoticeStatus::as_str))
        .bind(now)
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let notices = rows
            .into_iter()
            .map(to_notice)
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Page::from_rows(notices, page))
    }

    async fn live(&self, now: DateTime<Utc>) -> AppResult<Vec<Notice>> {
        // Generous: the service filters by platform, then keeps MAX_LIVE.
        let rows: Vec<NoticeRow> = sqlx::query_as(concat!(
            "SELECT ",
            notice_columns!(),
            " FROM notices
             WHERE active AND starts_at <= $1 AND (ends_at IS NULL OR ends_at > $1)
             ORDER BY CASE severity WHEN 'critical' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END,
                      starts_at DESC
             LIMIT $2"
        ))
        .bind(now)
        .bind(i64::try_from(MAX_LIVE * 10).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(to_notice).collect()
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Notice>> {
        let row: Option<NoticeRow> = sqlx::query_as(concat!(
            "SELECT ",
            notice_columns!(),
            " FROM notices WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_notice).transpose()
    }

    async fn insert(&self, notice: &Notice) -> AppResult<()> {
        sqlx::query(concat!(
            "INSERT INTO notices (",
            notice_columns!(),
            ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)"
        ))
        .bind(notice.id)
        .bind(Json(&notice.title))
        .bind(Json(&notice.body))
        .bind(notice.image_url.as_deref())
        .bind(notice.severity.as_str())
        .bind(platform_names(notice))
        .bind(notice.starts_at)
        .bind(notice.ends_at)
        .bind(notice.active)
        .bind(to_i32(notice.revision, "revision")?)
        .bind(notice.created_at)
        .bind(notice.updated_at)
        .bind(notice.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn update(&self, notice: &Notice) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE notices
             SET title = $2, body = $3, image_url = $4, severity = $5, platforms = $6,
                 starts_at = $7, ends_at = $8, active = $9, revision = $10, updated_at = $11,
                 updated_by = $12
             WHERE id = $1 AND revision = $10 - 1",
        )
        .bind(notice.id)
        .bind(Json(&notice.title))
        .bind(Json(&notice.body))
        .bind(notice.image_url.as_deref())
        .bind(notice.severity.as_str())
        .bind(platform_names(notice))
        .bind(notice.starts_at)
        .bind(notice.ends_at)
        .bind(notice.active)
        .bind(to_i32(notice.revision, "revision")?)
        .bind(notice.updated_at)
        .bind(notice.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM notices WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }
}
