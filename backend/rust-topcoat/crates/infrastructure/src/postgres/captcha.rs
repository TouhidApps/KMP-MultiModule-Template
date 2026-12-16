//! Sums that were already answered.

use app_core::error::AppResult;
use app_domain::captcha::UsedCaptchas;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgUsedCaptchas {
    pool: PgPool,
}

impl PgUsedCaptchas {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UsedCaptchas for PgUsedCaptchas {
    async fn use_once(
        &self,
        id: Uuid,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> AppResult<bool> {
        // Skips rows another request is deleting, so nobody waits.
        let done = sqlx::query(
            "WITH expired AS ( \
                 DELETE FROM used_captchas WHERE id IN ( \
                     SELECT id FROM used_captchas WHERE expires_at < $3 \
                     LIMIT 100 FOR UPDATE SKIP LOCKED)) \
             INSERT INTO used_captchas (id, expires_at) VALUES ($1, $2) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(expires_at)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(done.rows_affected() == 1)
    }
}
