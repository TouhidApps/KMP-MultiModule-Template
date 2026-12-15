//! App installs.

use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::{
    app_status::Platform,
    devices::{Device, DeviceCheckIn, DeviceFilter, DeviceRepository, DeviceStats},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db_error, like_pattern, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgDeviceRepository {
    pool: PgPool,
}

impl PgDeviceRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct DeviceRow {
    id: Uuid,
    installation_id: Uuid,
    user_id: Option<Uuid>,
    user_email: Option<String>,
    platform: String,
    app_version: String,
    build: i32,
    os_version: Option<String>,
    model: Option<String>,
    locale: Option<String>,
    push_token: Option<String>,
    test_build: bool,
    test_marked: bool,
    created_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
}

impl DeviceRow {
    fn into_device(self) -> AppResult<Device> {
        Ok(Device {
            id: self.id,
            installation_id: self.installation_id,
            user_id: self.user_id,
            user_email: self.user_email,
            platform: self.platform.parse()?,
            app_version: self.app_version,
            build: to_u32(self.build, "build")?,
            os_version: self.os_version,
            model: self.model,
            locale: self.locale,
            push_token: self.push_token,
            test_build: self.test_build,
            test_marked: self.test_marked,
            created_at: self.created_at,
            last_seen_at: self.last_seen_at,
        })
    }
}

macro_rules! devices {
    ($rest:literal) => {
        concat!(
            "SELECT d.id, d.installation_id, d.user_id, u.email AS user_email, d.platform, \
             d.app_version, d.build, d.os_version, d.model, d.locale, d.push_token, \
             d.test_build, d.test_marked, d.created_at, d.last_seen_at \
             FROM app_devices d LEFT JOIN app_users u ON u.id = d.user_id ",
            $rest
        )
    };
}

#[async_trait]
impl DeviceRepository for PgDeviceRepository {
    async fn check_in(
        &self,
        check_in: &DeviceCheckIn,
        user_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<Device> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        if let Some(token) = &check_in.push_token {
            sqlx::query(
                "UPDATE app_devices SET push_token = NULL \
                 WHERE push_token = $1 AND installation_id <> $2",
            )
            .bind(token)
            .bind(check_in.installation_id)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        sqlx::query(
            "INSERT INTO app_devices (id, installation_id, user_id, platform, app_version, build, \
                 os_version, model, locale, push_token, test_build, created_at, last_seen_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $12, $11, $11) \
             ON CONFLICT (installation_id) DO UPDATE SET \
                 user_id = EXCLUDED.user_id, platform = EXCLUDED.platform, \
                 app_version = EXCLUDED.app_version, build = EXCLUDED.build, \
                 os_version = EXCLUDED.os_version, model = EXCLUDED.model, \
                 locale = EXCLUDED.locale, push_token = EXCLUDED.push_token, \
                 test_build = EXCLUDED.test_build, \
                 last_seen_at = EXCLUDED.last_seen_at",
        )
        .bind(Uuid::now_v7())
        .bind(check_in.installation_id)
        .bind(user_id)
        .bind(check_in.platform.as_str())
        .bind(&check_in.app_version)
        .bind(to_i32(check_in.build, "build")?)
        .bind(&check_in.os_version)
        .bind(&check_in.model)
        .bind(&check_in.locale)
        .bind(&check_in.push_token)
        .bind(now)
        .bind(check_in.test_build)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        let row: DeviceRow = sqlx::query_as(devices!("WHERE d.installation_id = $1"))
            .bind(check_in.installation_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        row.into_device()
    }

    async fn list(&self, filter: &DeviceFilter, page: &PageRequest) -> AppResult<Page<Device>> {
        let rows: Vec<DeviceRow> = sqlx::query_as(devices!(
            "WHERE ($1::text IS NULL OR u.email ILIKE $1 OR d.model ILIKE $1 OR d.app_version ILIKE $1)
               AND ($2::text IS NULL OR d.platform = $2)
               AND ($3::uuid IS NULL OR d.user_id = $3)
               AND ($4::timestamptz IS NULL OR (d.created_at, d.id) < ($4, $5))
               AND (NOT $7 OR d.test_build OR d.test_marked)
             ORDER BY d.created_at DESC, d.id DESC
             LIMIT $6"
        ))
        .bind(filter.search.as_deref().map(like_pattern))
        .bind(filter.platform.map(Platform::as_str))
        .bind(filter.user_id)
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .bind(filter.test_only)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let devices = rows
            .into_iter()
            .map(DeviceRow::into_device)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(devices, page))
    }

    async fn stats(&self, active_since: DateTime<Utc>) -> AppResult<DeviceStats> {
        let (total, active, with_push, test): (i64, i64, i64, i64) = sqlx::query_as(
            "SELECT count(*), \
                    count(*) FILTER (WHERE last_seen_at >= $1), \
                    count(*) FILTER (WHERE push_token IS NOT NULL), \
                    count(*) FILTER (WHERE test_build OR test_marked) \
             FROM app_devices",
        )
        .bind(active_since)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        let platforms: Vec<(String, i64)> = sqlx::query_as(
            "SELECT platform, count(*) FROM app_devices GROUP BY platform ORDER BY platform",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let mut by_platform = platforms
            .into_iter()
            .map(|(platform, count)| Ok((platform.parse()?, count.unsigned_abs())))
            .collect::<AppResult<Vec<(Platform, u64)>>>()?;
        by_platform.sort_by_key(|(platform, _)| Platform::ALL.iter().position(|p| p == platform));
        Ok(DeviceStats {
            total: total.unsigned_abs(),
            active: active.unsigned_abs(),
            with_push: with_push.unsigned_abs(),
            test: test.unsigned_abs(),
            by_platform,
        })
    }

    async fn set_test_marked(&self, id: Uuid, marked: bool) -> AppResult<Option<Device>> {
        let changed = sqlx::query("UPDATE app_devices SET test_marked = $2 WHERE id = $1")
            .bind(id)
            .bind(marked)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        if changed.rows_affected() == 0 {
            return Ok(None);
        }
        let row: DeviceRow = sqlx::query_as(devices!("WHERE d.id = $1"))
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        row.into_device().map(Some)
    }
}
