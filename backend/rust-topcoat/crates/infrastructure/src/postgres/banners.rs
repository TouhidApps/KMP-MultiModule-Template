use app_core::{
    error::{AppError, AppResult},
    locale::Localized,
    pagination::{Page, PageRequest},
};
use app_domain::{
    app_status::Platform,
    banners::{Banner, BannerFilter, BannerLink, BannerRepository, BannerStatus, Placement},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgBannerRepository {
    pool: PgPool,
}

impl PgBannerRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

macro_rules! banner_columns {
    () => {
        "id, title, image_url, link, placement, priority, platforms, starts_at, ends_at, active,
         clicks, revision, created_at, updated_at, updated_by"
    };
}

type BannerRow = (
    Uuid,
    Json<Localized>,
    Json<Localized>,
    Option<String>,
    String,
    i16,
    Vec<String>,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    bool,
    i64,
    i32,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<Uuid>,
);

fn to_banner(row: BannerRow) -> AppResult<Banner> {
    let (
        id,
        title,
        image_url,
        link,
        placement,
        priority,
        platforms,
        starts_at,
        ends_at,
        active,
        clicks,
        revision,
        created_at,
        updated_at,
        updated_by,
    ) = row;
    let corrupt = |what: &str| AppError::internal(format!("banner {id}: bad {what}"));
    Ok(Banner {
        id,
        title: title.0,
        image_url: image_url.0,
        link: link
            .map(|link| BannerLink::parse(&link).map_err(|_| corrupt("link")))
            .transpose()?,
        placement: placement
            .parse::<Placement>()
            .map_err(|_| corrupt("placement"))?,
        priority: u8::try_from(priority).map_err(|_| corrupt("priority"))?,
        platforms: platforms
            .iter()
            .map(|platform| platform.parse::<Platform>())
            .collect::<AppResult<_>>()?,
        starts_at,
        ends_at,
        active,
        clicks: u64::try_from(clicks).map_err(|_| corrupt("clicks"))?,
        revision: to_u32(revision, "revision")?,
        created_at,
        updated_at,
        updated_by,
    })
}

fn platform_names(banner: &Banner) -> Vec<&'static str> {
    banner.platforms.iter().map(|p| p.as_str()).collect()
}

#[async_trait]
impl BannerRepository for PgBannerRepository {
    async fn list(
        &self,
        filter: &BannerFilter,
        now: DateTime<Utc>,
        page: &PageRequest,
    ) -> AppResult<Page<Banner>> {
        let rows: Vec<BannerRow> = sqlx::query_as(concat!(
            "SELECT ",
            banner_columns!(),
            " FROM banners
             WHERE ",
            schedule_status_matches!(),
            "
               AND ($3::text IS NULL OR placement = $3)
               AND ($4::timestamptz IS NULL OR (created_at, id) < ($4, $5))
             ORDER BY created_at DESC, id DESC
             LIMIT $6"
        ))
        .bind(filter.status.map(BannerStatus::as_str))
        .bind(now)
        .bind(filter.placement.map(Placement::as_str))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let banners = rows
            .into_iter()
            .map(to_banner)
            .collect::<AppResult<Vec<_>>>()?;
        Ok(Page::from_rows(banners, page))
    }

    async fn live(&self, now: DateTime<Utc>) -> AppResult<Vec<Banner>> {
        // A generous cap: the service filters by platform and placement,
        // then keeps MAX_LIVE.
        let rows: Vec<BannerRow> = sqlx::query_as(concat!(
            "SELECT ",
            banner_columns!(),
            " FROM banners
             WHERE active AND starts_at <= $1 AND (ends_at IS NULL OR ends_at > $1)
             ORDER BY placement, priority DESC, starts_at DESC
             LIMIT 500"
        ))
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(to_banner).collect()
    }

    async fn get(&self, id: Uuid) -> AppResult<Option<Banner>> {
        let row: Option<BannerRow> = sqlx::query_as(concat!(
            "SELECT ",
            banner_columns!(),
            " FROM banners WHERE id = $1"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(to_banner).transpose()
    }

    async fn insert(&self, banner: &Banner) -> AppResult<()> {
        sqlx::query(concat!(
            "INSERT INTO banners (",
            banner_columns!(),
            ") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)"
        ))
        .bind(banner.id)
        .bind(Json(&banner.title))
        .bind(Json(&banner.image_url))
        .bind(banner.link.as_ref().map(ToString::to_string))
        .bind(banner.placement.as_str())
        .bind(i16::from(banner.priority))
        .bind(platform_names(banner))
        .bind(banner.starts_at)
        .bind(banner.ends_at)
        .bind(banner.active)
        .bind(i64::try_from(banner.clicks).unwrap_or(i64::MAX))
        .bind(to_i32(banner.revision, "revision")?)
        .bind(banner.created_at)
        .bind(banner.updated_at)
        .bind(banner.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn update(&self, banner: &Banner) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE banners
             SET title = $2, image_url = $3, link = $4, placement = $5, priority = $6,
                 platforms = $7, starts_at = $8, ends_at = $9, active = $10, revision = $11,
                 updated_at = $12, updated_by = $13
             WHERE id = $1 AND revision = $11 - 1",
        )
        .bind(banner.id)
        .bind(Json(&banner.title))
        .bind(Json(&banner.image_url))
        .bind(banner.link.as_ref().map(ToString::to_string))
        .bind(banner.placement.as_str())
        .bind(i16::from(banner.priority))
        .bind(platform_names(banner))
        .bind(banner.starts_at)
        .bind(banner.ends_at)
        .bind(banner.active)
        .bind(to_i32(banner.revision, "revision")?)
        .bind(banner.updated_at)
        .bind(banner.updated_by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM banners WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn add_click(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE banners SET clicks = clicks + 1
             WHERE id = $1 AND active AND starts_at <= $2 AND (ends_at IS NULL OR ends_at > $2)",
        )
        .bind(id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }
}
