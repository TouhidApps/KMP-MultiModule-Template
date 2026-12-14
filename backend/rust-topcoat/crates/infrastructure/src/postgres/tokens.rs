use app_core::error::{AppError, AppResult};
use app_domain::auth::{OneTimeToken, OneTimeTokenRepository, TokenPurpose};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db_error, to_u32};

#[derive(Debug, Clone)]
pub struct PgOneTimeTokenRepository {
    pool: PgPool,
}

impl PgOneTimeTokenRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Removes expired tokens. Call it periodically from a background task.
    pub async fn delete_expired(&self, now: DateTime<Utc>) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM admin_one_time_tokens WHERE expires_at <= $1")
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected())
    }
}

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: Uuid,
    admin_id: Uuid,
    purpose: String,
    token_hash: Vec<u8>,
    expires_at: DateTime<Utc>,
    failed_attempts: i32,
}

impl TokenRow {
    fn into_token(self) -> AppResult<OneTimeToken> {
        Ok(OneTimeToken {
            id: self.id,
            admin_id: self.admin_id,
            purpose: self.purpose.parse()?,
            hash: self
                .token_hash
                .try_into()
                .map_err(|_| AppError::internal("stored token hash is not 32 bytes"))?,
            expires_at: self.expires_at,
            failed_attempts: to_u32(self.failed_attempts, "failed_attempts")?,
        })
    }
}

#[async_trait]
impl OneTimeTokenRepository for PgOneTimeTokenRepository {
    async fn insert(&self, token: &OneTimeToken) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO admin_one_time_tokens (id, admin_id, purpose, token_hash, expires_at)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(token.id)
        .bind(token.admin_id)
        .bind(token.purpose.as_str())
        .bind(token.hash.as_slice())
        .bind(token.expires_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn latest_active(
        &self,
        admin_id: Uuid,
        purpose: TokenPurpose,
        now: DateTime<Utc>,
    ) -> AppResult<Option<OneTimeToken>> {
        let row: Option<TokenRow> = sqlx::query_as(
            "SELECT id, admin_id, purpose, token_hash, expires_at, failed_attempts
             FROM admin_one_time_tokens
             WHERE admin_id = $1 AND purpose = $2 AND used_at IS NULL AND expires_at > $3
             ORDER BY created_at DESC, id DESC
             LIMIT 1",
        )
        .bind(admin_id)
        .bind(purpose.as_str())
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(TokenRow::into_token).transpose()
    }

    async fn find_active_by_hash(
        &self,
        purpose: TokenPurpose,
        hash: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<OneTimeToken>> {
        let row: Option<TokenRow> = sqlx::query_as(
            "SELECT id, admin_id, purpose, token_hash, expires_at, failed_attempts
             FROM admin_one_time_tokens
             WHERE token_hash = $1 AND purpose = $2 AND used_at IS NULL AND expires_at > $3",
        )
        .bind(hash.as_slice())
        .bind(purpose.as_str())
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(TokenRow::into_token).transpose()
    }

    async fn record_failed_attempt(&self, id: Uuid) -> AppResult<()> {
        sqlx::query(
            "UPDATE admin_one_time_tokens SET failed_attempts = failed_attempts + 1 WHERE id = $1",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn consume(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool> {
        // `used_at IS NULL` makes this atomic: of two parallel requests, one wins.
        let result = sqlx::query(
            "UPDATE admin_one_time_tokens SET used_at = $2 WHERE id = $1 AND used_at IS NULL",
        )
        .bind(id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn revoke_all(&self, admin_id: Uuid, purpose: TokenPurpose) -> AppResult<()> {
        sqlx::query(
            "UPDATE admin_one_time_tokens SET used_at = now()
             WHERE admin_id = $1 AND purpose = $2 AND used_at IS NULL",
        )
        .bind(admin_id)
        .bind(purpose.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }
}
