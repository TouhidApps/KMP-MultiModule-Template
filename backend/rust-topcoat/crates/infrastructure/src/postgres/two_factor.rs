use app_core::error::AppResult;
use app_domain::auth::{TwoFactor, TwoFactorRepository};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgTwoFactorRepository {
    pool: PgPool,
}

impl PgTwoFactorRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

type Row = (
    Uuid,
    Vec<u8>,
    Option<DateTime<Utc>>,
    Option<i64>,
    DateTime<Utc>,
);

#[async_trait]
impl TwoFactorRepository for PgTwoFactorRepository {
    async fn find(&self, admin_id: Uuid) -> AppResult<Option<TwoFactor>> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT admin_id, secret, enabled_at, last_used_step, created_at \
             FROM admin_two_factor WHERE admin_id = $1",
        )
        .bind(admin_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(row.map(
            |(admin_id, secret, enabled_at, last_used_step, created_at)| TwoFactor {
                admin_id,
                secret,
                enabled_at,
                last_used_step,
                created_at,
            },
        ))
    }

    async fn save_pending(&self, two_factor: &TwoFactor) -> AppResult<bool> {
        let result = sqlx::query(
            "INSERT INTO admin_two_factor (admin_id, secret, created_at) VALUES ($1, $2, $3) \
             ON CONFLICT (admin_id) DO UPDATE \
                 SET secret = EXCLUDED.secret, created_at = EXCLUDED.created_at, \
                     last_used_step = NULL \
                 WHERE admin_two_factor.enabled_at IS NULL",
        )
        .bind(two_factor.admin_id)
        .bind(&two_factor.secret)
        .bind(two_factor.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn enable(&self, admin_id: Uuid, at: DateTime<Utc>, step: i64) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE admin_two_factor SET enabled_at = $2, last_used_step = $3 \
             WHERE admin_id = $1 AND enabled_at IS NULL",
        )
        .bind(admin_id)
        .bind(at)
        .bind(step)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn use_step(&self, admin_id: Uuid, step: i64) -> AppResult<bool> {
        // The condition makes two requests racing with one code fail but one.
        let result = sqlx::query(
            "UPDATE admin_two_factor SET last_used_step = $2 \
             WHERE admin_id = $1 AND (last_used_step IS NULL OR last_used_step < $2)",
        )
        .bind(admin_id)
        .bind(step)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn delete(&self, admin_id: Uuid) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query("DELETE FROM admin_recovery_codes WHERE admin_id = $1")
            .bind(admin_id)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        sqlx::query("DELETE FROM admin_two_factor WHERE admin_id = $1")
            .bind(admin_id)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }

    async fn replace_recovery_codes(&self, admin_id: Uuid, hashes: &[[u8; 32]]) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query("DELETE FROM admin_recovery_codes WHERE admin_id = $1")
            .bind(admin_id)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        for hash in hashes {
            sqlx::query(
                "INSERT INTO admin_recovery_codes (id, admin_id, code_hash) VALUES ($1, $2, $3)",
            )
            .bind(Uuid::now_v7())
            .bind(admin_id)
            .bind(hash.as_slice())
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        tx.commit().await.map_err(db_error)
    }

    async fn use_recovery_code(
        &self,
        admin_id: Uuid,
        hash: &[u8; 32],
        at: DateTime<Utc>,
    ) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE admin_recovery_codes SET used_at = $3 \
             WHERE id = (SELECT id FROM admin_recovery_codes \
                         WHERE admin_id = $1 AND code_hash = $2 AND used_at IS NULL \
                         LIMIT 1 FOR UPDATE)",
        )
        .bind(admin_id)
        .bind(hash.as_slice())
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn recovery_codes_left(&self, admin_id: Uuid) -> AppResult<u64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM admin_recovery_codes WHERE admin_id = $1 AND used_at IS NULL",
        )
        .bind(admin_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(u64::try_from(count).unwrap_or(0))
    }
}
