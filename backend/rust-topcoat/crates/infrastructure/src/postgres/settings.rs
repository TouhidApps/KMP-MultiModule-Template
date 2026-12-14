use app_core::error::AppResult;
use app_domain::settings::{SettingsRepository, StoredSettings};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgSettingsRepository {
    pool: PgPool,
}

impl PgSettingsRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SettingsRepository for PgSettingsRepository {
    async fn load(&self) -> AppResult<StoredSettings> {
        // One statement, so the values and the version are consistent.
        let row: (i64, Vec<String>, Vec<String>) = sqlx::query_as(
            "SELECT s.version,
                    ARRAY(SELECT key FROM settings ORDER BY key),
                    ARRAY(SELECT value FROM settings ORDER BY key)
             FROM settings_state s",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        let (version, keys, values) = row;
        Ok(StoredSettings {
            version,
            values: keys.into_iter().zip(values).collect(),
        })
    }

    async fn save(
        &self,
        changes: &[(String, String)],
        admin_id: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<i64> {
        let (keys, values): (Vec<&str>, Vec<&str>) = changes
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .unzip();
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query(
            "INSERT INTO settings (key, value, updated_by, updated_at)
             SELECT key, value, $3, $4 FROM unnest($1::text[], $2::text[]) AS t (key, value)
             ON CONFLICT (key) DO UPDATE
             SET value = EXCLUDED.value, updated_by = EXCLUDED.updated_by,
                 updated_at = EXCLUDED.updated_at",
        )
        .bind(keys)
        .bind(values)
        .bind(admin_id)
        .bind(at)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        let version: i64 =
            sqlx::query_scalar("UPDATE settings_state SET version = version + 1 RETURNING version")
                .fetch_one(&mut *tx)
                .await
                .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(version)
    }
}
