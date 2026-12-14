use app_core::error::AppResult;
use app_domain::auth::{AdminSession, SessionKey, SessionRepository};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgSessionRepository {
    pool: PgPool,
}

impl PgSessionRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionRepository for PgSessionRepository {
    async fn insert(&self, session: &AdminSession) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO admin_sessions (token_hash, admin_id, expires_at) VALUES ($1, $2, $3)",
        )
        .bind(session.key.0.as_slice())
        .bind(session.admin_id)
        .bind(session.expires_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn find(&self, key: &SessionKey) -> AppResult<Option<AdminSession>> {
        let row: Option<(Uuid, DateTime<Utc>)> =
            sqlx::query_as("SELECT admin_id, expires_at FROM admin_sessions WHERE token_hash = $1")
                .bind(key.0.as_slice())
                .fetch_optional(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(row.map(|(admin_id, expires_at)| AdminSession {
            key: *key,
            admin_id,
            expires_at,
        }))
    }

    async fn delete(&self, key: &SessionKey) -> AppResult<()> {
        sqlx::query("DELETE FROM admin_sessions WHERE token_hash = $1")
            .bind(key.0.as_slice())
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn delete_expired(&self, now: DateTime<Utc>) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM admin_sessions WHERE expires_at < $1")
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected())
    }

    async fn delete_others(&self, admin_id: Uuid, keep: &SessionKey) -> AppResult<u64> {
        let result =
            sqlx::query("DELETE FROM admin_sessions WHERE admin_id = $1 AND token_hash <> $2")
                .bind(admin_id)
                .bind(keep.0.as_slice())
                .execute(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(result.rows_affected())
    }

    async fn count_active(&self, admin_id: Uuid, now: DateTime<Utc>) -> AppResult<u64> {
        let (count,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM admin_sessions WHERE admin_id = $1 AND expires_at > $2",
        )
        .bind(admin_id)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(u64::try_from(count).unwrap_or(0))
    }

    async fn delete_for_admin(&self, admin_id: Uuid) -> AppResult<()> {
        sqlx::query("DELETE FROM admin_sessions WHERE admin_id = $1")
            .bind(admin_id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }
}
