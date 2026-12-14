use app_core::error::AppResult;
use app_domain::app_status::{AppStatusRepository, Maintenance, Platform, ReleasePolicy};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgAppStatusRepository {
    pool: PgPool,
}

impl PgAppStatusRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct PolicyRow {
    platform: String,
    latest_version: String,
    latest_build: i32,
    min_supported_build: i32,
    store_url: String,
    soft_update_enabled: bool,
    remind_after_hours: i32,
    message: Option<String>,
    updated_at: DateTime<Utc>,
}

impl PolicyRow {
    fn into_policy(self) -> AppResult<ReleasePolicy> {
        Ok(ReleasePolicy {
            platform: self.platform.parse()?,
            latest_version: self.latest_version,
            latest_build: to_u32(self.latest_build, "latest_build")?,
            min_supported_build: to_u32(self.min_supported_build, "min_supported_build")?,
            store_url: self.store_url,
            soft_update_enabled: self.soft_update_enabled,
            remind_after_hours: to_u32(self.remind_after_hours, "remind_after_hours")?,
            message: self.message,
            updated_at: self.updated_at,
        })
    }
}

#[async_trait]
impl AppStatusRepository for PgAppStatusRepository {
    async fn release_policy(&self, platform: Platform) -> AppResult<Option<ReleasePolicy>> {
        let row: Option<PolicyRow> = sqlx::query_as(
            "SELECT platform, latest_version, latest_build, min_supported_build,
                    store_url, soft_update_enabled, remind_after_hours, message, updated_at
             FROM release_policies
             WHERE platform = $1",
        )
        .bind(platform.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(PolicyRow::into_policy).transpose()
    }

    async fn release_policies(&self) -> AppResult<Vec<ReleasePolicy>> {
        let rows: Vec<PolicyRow> = sqlx::query_as(
            "SELECT platform, latest_version, latest_build, min_supported_build,
                    store_url, soft_update_enabled, remind_after_hours, message, updated_at
             FROM release_policies
             ORDER BY platform",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(PolicyRow::into_policy).collect()
    }

    async fn save_release_policy(&self, policy: &ReleasePolicy) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO release_policies (platform, latest_version, latest_build, min_supported_build,
                 store_url, soft_update_enabled, remind_after_hours, message, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (platform) DO UPDATE SET
                 latest_version = EXCLUDED.latest_version,
                 latest_build = EXCLUDED.latest_build,
                 min_supported_build = EXCLUDED.min_supported_build,
                 store_url = EXCLUDED.store_url,
                 soft_update_enabled = EXCLUDED.soft_update_enabled,
                 remind_after_hours = EXCLUDED.remind_after_hours,
                 message = EXCLUDED.message,
                 updated_at = EXCLUDED.updated_at",
        )
        .bind(policy.platform.as_str())
        .bind(&policy.latest_version)
        .bind(to_i32(policy.latest_build, "latest_build")?)
        .bind(to_i32(policy.min_supported_build, "min_supported_build")?)
        .bind(&policy.store_url)
        .bind(policy.soft_update_enabled)
        .bind(to_i32(policy.remind_after_hours, "remind_after_hours")?)
        .bind(policy.message.as_deref())
        .bind(policy.updated_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn maintenance(&self) -> AppResult<Maintenance> {
        let row: Option<(bool, Option<String>, Option<DateTime<Utc>>)> =
            sqlx::query_as("SELECT enabled, message, started_at FROM maintenance WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(
            row.map_or_else(Maintenance::default, |(enabled, message, started_at)| {
                Maintenance {
                    enabled,
                    message,
                    started_at,
                }
            }),
        )
    }

    async fn save_maintenance(&self, maintenance: &Maintenance) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO maintenance (id, enabled, message, started_at) VALUES (1, $1, $2, $3)
             ON CONFLICT (id) DO UPDATE SET
                 enabled = EXCLUDED.enabled, message = EXCLUDED.message, started_at = EXCLUDED.started_at",
        )
        .bind(maintenance.enabled)
        .bind(maintenance.message.as_deref())
        .bind(maintenance.started_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}
