use app_core::error::{AppError, AppResult};
use app_domain::{
    app_status::Platform,
    features::{FeatureRepository, FeatureRule, StoredFeature},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db_error, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgFeatureRepository {
    pool: PgPool,
}

impl PgFeatureRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

type FeatureRow = (String, bool, Vec<String>, Option<i32>, i16, DateTime<Utc>);

fn to_stored(row: FeatureRow) -> AppResult<StoredFeature> {
    let (key, enabled, platforms, min_build, rollout_percent, updated_at) = row;
    Ok(StoredFeature {
        key,
        rule: FeatureRule {
            enabled,
            platforms: platforms
                .iter()
                .map(|platform| platform.parse::<Platform>())
                .collect::<AppResult<_>>()?,
            min_build: min_build
                .map(|build| to_u32(build, "min_build"))
                .transpose()?,
            rollout_percent: u8::try_from(rollout_percent)
                .map_err(|_| AppError::internal("bad `rollout_percent`"))?,
        },
        updated_at,
    })
}

#[async_trait]
impl FeatureRepository for PgFeatureRepository {
    async fn load(&self) -> AppResult<Vec<StoredFeature>> {
        let rows: Vec<FeatureRow> = sqlx::query_as(
            "SELECT key, enabled, platforms, min_build, rollout_percent, updated_at
             FROM feature_switches ORDER BY key",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(to_stored).collect()
    }

    async fn save(
        &self,
        key: &str,
        rule: &FeatureRule,
        admin_id: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        let platforms: Vec<&str> = rule.platforms.iter().map(|p| p.as_str()).collect();
        let min_build = rule
            .min_build
            .map(|build| to_i32(build, "min_build"))
            .transpose()?;
        sqlx::query(
            "INSERT INTO feature_switches
                 (key, enabled, platforms, min_build, rollout_percent, updated_by, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (key) DO UPDATE
             SET enabled = EXCLUDED.enabled, platforms = EXCLUDED.platforms,
                 min_build = EXCLUDED.min_build, rollout_percent = EXCLUDED.rollout_percent,
                 updated_by = EXCLUDED.updated_by, updated_at = EXCLUDED.updated_at",
        )
        .bind(key)
        .bind(rule.enabled)
        .bind(platforms)
        .bind(min_build)
        .bind(i16::from(rule.rollout_percent))
        .bind(admin_id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}
