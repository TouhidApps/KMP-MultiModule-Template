//! App user accounts, token pairs and emailed codes.

use app_core::error::{AppError, AppResult};
use app_domain::users::{
    AppUser,
    account::{
        AccountCredentials, AccountRepository, AppCodeRepository, AppTokenRepository, EmailCode,
        IdentityProvider, SignInEvent, SignInHistoryRepository, TokenPair,
    },
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{db_error, to_u32};

#[derive(Debug, Clone)]
pub struct PgAccountRepository {
    pool: PgPool,
}

impl PgAccountRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct CredentialsRow {
    id: Uuid,
    email: String,
    name: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    last_sign_in_at: Option<DateTime<Utc>>,
    password_hash: Option<String>,
}

impl CredentialsRow {
    fn into_credentials(self) -> AppResult<AccountCredentials> {
        Ok(AccountCredentials {
            user: AppUser {
                id: self.id,
                email: self.email,
                name: self.name,
                status: self.status.parse()?,
                created_at: self.created_at,
                last_sign_in_at: self.last_sign_in_at,
            },
            password_hash: self.password_hash,
        })
    }
}

macro_rules! credentials {
    ($where:literal) => {
        concat!(
            "SELECT id, email, name, status, created_at, last_sign_in_at, password_hash \
             FROM app_users WHERE ",
            $where
        )
    };
}

#[async_trait]
impl AccountRepository for PgAccountRepository {
    async fn find_credentials(&self, email: &str) -> AppResult<Option<AccountCredentials>> {
        let row: Option<CredentialsRow> = sqlx::query_as(credentials!("email = $1"))
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(CredentialsRow::into_credentials).transpose()
    }

    async fn find_credentials_by_id(&self, id: Uuid) -> AppResult<Option<AccountCredentials>> {
        let row: Option<CredentialsRow> = sqlx::query_as(credentials!("id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(CredentialsRow::into_credentials).transpose()
    }

    async fn create(&self, user: &AppUser, password_hash: Option<&str>) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO app_users (id, email, name, status, created_at, password_hash) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(user.id)
        .bind(&user.email)
        .bind(&user.name)
        .bind(user.status.as_str())
        .bind(user.created_at)
        .bind(password_hash)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn find_by_identity(
        &self,
        provider: IdentityProvider,
        subject: &str,
    ) -> AppResult<Option<AccountCredentials>> {
        let row: Option<CredentialsRow> = sqlx::query_as(credentials!(
            "id = (SELECT user_id FROM app_user_identities WHERE provider = $1 AND subject = $2)"
        ))
        .bind(provider.as_str())
        .bind(subject)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(CredentialsRow::into_credentials).transpose()
    }

    async fn link_identity(
        &self,
        user_id: Uuid,
        provider: IdentityProvider,
        subject: &str,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO app_user_identities (provider, subject, user_id, created_at) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (provider, subject) DO NOTHING",
        )
        .bind(provider.as_str())
        .bind(subject)
        .bind(user_id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn identities(&self, user_id: Uuid) -> AppResult<Vec<IdentityProvider>> {
        let linked: Vec<String> =
            sqlx::query_scalar("SELECT provider FROM app_user_identities WHERE user_id = $1")
                .bind(user_id)
                .fetch_all(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(IdentityProvider::ALL
            .into_iter()
            .filter(|provider| linked.iter().any(|name| name == provider.as_str()))
            .collect())
    }

    async fn record_sign_in(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query("UPDATE app_users SET last_sign_in_at = $2 WHERE id = $1")
            .bind(id)
            .bind(at)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM app_users WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn update_name(&self, id: Uuid, name: Option<&str>) -> AppResult<()> {
        sqlx::query("UPDATE app_users SET name = $2 WHERE id = $1")
            .bind(id)
            .bind(name)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn update_password(&self, id: Uuid, password_hash: &str) -> AppResult<()> {
        sqlx::query("UPDATE app_users SET password_hash = $2 WHERE id = $1")
            .bind(id)
            .bind(password_hash)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn update_email(&self, id: Uuid, email: &str) -> AppResult<()> {
        sqlx::query("UPDATE app_users SET email = $2 WHERE id = $1")
            .bind(id)
            .bind(email)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn photo(&self, id: Uuid) -> AppResult<Option<Uuid>> {
        let photo: Option<Option<Uuid>> =
            sqlx::query_scalar("SELECT photo_file_id FROM app_users WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(photo.flatten())
    }

    async fn set_photo(&self, id: Uuid, file_id: Option<Uuid>) -> AppResult<Option<Uuid>> {
        // The old value comes from the same statement, so two uploads at
        // once each get the photo they replaced.
        let previous: Option<Option<Uuid>> = sqlx::query_scalar(
            "UPDATE app_users u SET photo_file_id = $2 \
             FROM (SELECT id, photo_file_id FROM app_users WHERE id = $1 FOR UPDATE) old \
             WHERE u.id = old.id RETURNING old.photo_file_id",
        )
        .bind(id)
        .bind(file_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(previous.flatten())
    }
}

#[derive(Debug, Clone)]
pub struct PgAppTokenRepository {
    pool: PgPool,
}

impl PgAppTokenRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: Uuid,
    user_id: Uuid,
    family_id: Uuid,
    access_hash: Vec<u8>,
    refresh_hash: Vec<u8>,
    access_expires_at: DateTime<Utc>,
    refresh_expires_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}

fn hash32(bytes: Vec<u8>, column: &str) -> AppResult<[u8; 32]> {
    bytes
        .try_into()
        .map_err(|_| AppError::internal(format!("`{column}` is not 32 bytes")))
}

impl TokenRow {
    fn into_pair(self) -> AppResult<TokenPair> {
        Ok(TokenPair {
            id: self.id,
            user_id: self.user_id,
            family_id: self.family_id,
            access_hash: hash32(self.access_hash, "access_hash")?,
            refresh_hash: hash32(self.refresh_hash, "refresh_hash")?,
            access_expires_at: self.access_expires_at,
            refresh_expires_at: self.refresh_expires_at,
            created_at: self.created_at,
            used_at: self.used_at,
            revoked_at: self.revoked_at,
        })
    }
}

macro_rules! tokens {
    ($where:literal) => {
        concat!(
            "SELECT id, user_id, family_id, access_hash, refresh_hash, access_expires_at, \
             refresh_expires_at, created_at, used_at, revoked_at FROM app_user_tokens WHERE ",
            $where
        )
    };
}

#[async_trait]
impl AppTokenRepository for PgAppTokenRepository {
    async fn insert(&self, pair: &TokenPair) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO app_user_tokens (id, user_id, family_id, access_hash, refresh_hash, \
                 access_expires_at, refresh_expires_at, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(pair.id)
        .bind(pair.user_id)
        .bind(pair.family_id)
        .bind(pair.access_hash.as_slice())
        .bind(pair.refresh_hash.as_slice())
        .bind(pair.access_expires_at)
        .bind(pair.refresh_expires_at)
        .bind(pair.created_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn find_by_access(
        &self,
        hash: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<TokenPair>> {
        let row: Option<TokenRow> = sqlx::query_as(tokens!(
            "access_hash = $1 AND access_expires_at > $2 AND revoked_at IS NULL"
        ))
        .bind(hash.as_slice())
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(TokenRow::into_pair).transpose()
    }

    async fn find_by_refresh(&self, hash: &[u8; 32]) -> AppResult<Option<TokenPair>> {
        let row: Option<TokenRow> = sqlx::query_as(tokens!("refresh_hash = $1"))
            .bind(hash.as_slice())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(TokenRow::into_pair).transpose()
    }

    async fn mark_used(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let result = sqlx::query(
            "UPDATE app_user_tokens SET used_at = $2 \
             WHERE id = $1 AND used_at IS NULL AND revoked_at IS NULL",
        )
        .bind(id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn revoke_family(&self, family_id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query(
            "UPDATE app_user_tokens SET revoked_at = $2 WHERE family_id = $1 AND revoked_at IS NULL",
        )
        .bind(family_id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn count_active_families(&self, user_id: Uuid, now: DateTime<Utc>) -> AppResult<u64> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT family_id) FROM app_user_tokens \
             WHERE user_id = $1 AND used_at IS NULL AND revoked_at IS NULL \
               AND refresh_expires_at > $2",
        )
        .bind(user_id)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(u64::try_from(count).unwrap_or_default())
    }

    async fn revoke_user(&self, user_id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query(
            "UPDATE app_user_tokens SET revoked_at = $2 WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn revoke_user_except(
        &self,
        user_id: Uuid,
        keep: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE app_user_tokens SET revoked_at = $3 \
             WHERE user_id = $1 AND family_id <> $2 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .bind(keep)
        .bind(at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM app_user_tokens WHERE refresh_expires_at < $1")
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected())
    }
}

#[derive(Debug, Clone)]
pub struct PgAppCodeRepository {
    pool: PgPool,
}

impl PgAppCodeRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

type CodeRow = (Uuid, String, Vec<u8>, DateTime<Utc>, i32);

#[async_trait]
impl AppCodeRepository for PgAppCodeRepository {
    async fn insert(&self, code: &EmailCode) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO app_user_codes (id, email, code_hash, expires_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(code.id)
        .bind(&code.email)
        .bind(code.hash.as_slice())
        .bind(code.expires_at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn latest_active(&self, email: &str, now: DateTime<Utc>) -> AppResult<Option<EmailCode>> {
        let row: Option<CodeRow> = sqlx::query_as(
            "SELECT id, email, code_hash, expires_at, failed_attempts FROM app_user_codes \
             WHERE email = $1 AND used_at IS NULL AND expires_at > $2 \
             ORDER BY expires_at DESC LIMIT 1",
        )
        .bind(email)
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(|(id, email, hash, expires_at, failed_attempts)| {
            Ok(EmailCode {
                id,
                email,
                hash: hash32(hash, "code_hash")?,
                expires_at,
                failed_attempts: to_u32(failed_attempts, "failed_attempts")?,
            })
        })
        .transpose()
    }

    async fn record_failed_attempt(&self, id: Uuid) -> AppResult<()> {
        sqlx::query(
            "UPDATE app_user_codes SET failed_attempts = failed_attempts + 1 WHERE id = $1",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn consume(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool> {
        let result =
            sqlx::query("UPDATE app_user_codes SET used_at = $2 WHERE id = $1 AND used_at IS NULL")
                .bind(id)
                .bind(at)
                .execute(&self.pool)
                .await
                .map_err(db_error)?;
        Ok(result.rows_affected() == 1)
    }

    async fn revoke_all(&self, email: &str, at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query("UPDATE app_user_codes SET used_at = $2 WHERE email = $1 AND used_at IS NULL")
            .bind(email)
            .bind(at)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM app_user_codes WHERE expires_at < $1")
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected())
    }
}

/// The `app_user_sign_ins` table.
#[derive(Debug, Clone)]
pub struct PgSignInHistoryRepository {
    pool: PgPool,
}

impl PgSignInHistoryRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

type SignInRow = (
    Uuid,
    Uuid,
    String,
    Option<String>,
    Option<String>,
    DateTime<Utc>,
);

#[async_trait]
impl SignInHistoryRepository for PgSignInHistoryRepository {
    async fn record(&self, event: &SignInEvent) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO app_user_sign_ins (id, user_id, method, ip, user_agent, at) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(event.id)
        .bind(event.user_id)
        .bind(event.method.as_str())
        .bind(&event.ip)
        .bind(&event.user_agent)
        .bind(event.at)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn for_user(&self, user_id: Uuid, limit: u32) -> AppResult<Vec<SignInEvent>> {
        let rows: Vec<SignInRow> = sqlx::query_as(
            "SELECT id, user_id, method, ip, user_agent, at FROM app_user_sign_ins \
             WHERE user_id = $1 ORDER BY at DESC, id DESC LIMIT $2",
        )
        .bind(user_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(id, user_id, method, ip, user_agent, at)| {
                Ok(SignInEvent {
                    id,
                    user_id,
                    method: method.parse()?,
                    ip,
                    user_agent,
                    at,
                })
            })
            .collect()
    }

    async fn delete_before(&self, before: DateTime<Utc>) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM app_user_sign_ins WHERE at < $1")
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(result.rows_affected())
    }
}
