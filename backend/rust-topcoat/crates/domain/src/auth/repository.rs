use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{
    Admin, AdminCredentials, AdminSession, AdminStatus, OneTimeToken, SessionKey, TokenPurpose,
    TwoFactor,
};
use crate::shared::Email;

#[async_trait]
pub trait AdminRepository: Send + Sync {
    async fn find(&self, id: Uuid) -> AppResult<Option<Admin>>;
    async fn find_by_email(&self, email: &Email) -> AppResult<Option<Admin>>;
    async fn find_credentials(&self, email: &Email) -> AppResult<Option<AdminCredentials>>;
    async fn count(&self) -> AppResult<u64>;
    async fn count_with_status(&self, status: AdminStatus) -> AppResult<u64>;
    /// Newest first, `(created_at DESC, id DESC)`.
    async fn list(&self, page: &PageRequest) -> AppResult<Page<Admin>>;
    /// Fails with `conflict` when the email is taken.
    async fn insert(&self, admin: &Admin, password_hash: &str) -> AppResult<()>;
    /// Returns `false` when no admin has this id.
    async fn set_status(&self, id: Uuid, status: AdminStatus) -> AppResult<bool>;
    async fn set_password_hash(&self, id: Uuid, password_hash: &str) -> AppResult<bool>;
    async fn set_name(&self, id: Uuid, name: &str) -> AppResult<bool>;
    /// Fails with `conflict` when the email is taken.
    async fn set_email(&self, id: Uuid, email: &Email) -> AppResult<bool>;
    /// Returns `false` when no admin has this id.
    async fn set_role(&self, id: Uuid, role_id: Uuid) -> AppResult<bool>;
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn insert(&self, session: &AdminSession) -> AppResult<()>;
    async fn find(&self, key: &SessionKey) -> AppResult<Option<AdminSession>>;
    async fn delete(&self, key: &SessionKey) -> AppResult<()>;
    /// Signs the admin out everywhere (after a password reset or when disabled).
    async fn delete_for_admin(&self, admin_id: Uuid) -> AppResult<()>;
    /// Ends every session of `admin_id` except `keep`. Returns how many.
    async fn delete_others(&self, admin_id: Uuid, keep: &SessionKey) -> AppResult<u64>;
    /// Sessions of `admin_id` that have not expired at `now`.
    async fn count_active(&self, admin_id: Uuid, now: DateTime<Utc>) -> AppResult<u64>;
    /// Removes sessions that expired before `now`. Returns how many.
    async fn delete_expired(&self, now: DateTime<Utc>) -> AppResult<u64>;
}

#[async_trait]
pub trait OneTimeTokenRepository: Send + Sync {
    async fn insert(&self, token: &OneTimeToken) -> AppResult<()>;
    /// The newest unused, unexpired token of `purpose` for the admin.
    async fn latest_active(
        &self,
        admin_id: Uuid,
        purpose: TokenPurpose,
        now: DateTime<Utc>,
    ) -> AppResult<Option<OneTimeToken>>;
    /// An unused, unexpired token with this hash.
    async fn find_active_by_hash(
        &self,
        purpose: TokenPurpose,
        hash: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<OneTimeToken>>;
    async fn record_failed_attempt(&self, id: Uuid) -> AppResult<()>;
    /// Marks the token used. `false` when it was already used (lost a race).
    async fn consume(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool>;
    /// Invalidates every unused token of `purpose` for the admin.
    async fn revoke_all(&self, admin_id: Uuid, purpose: TokenPurpose) -> AppResult<()>;
    /// Removes codes and links that expired before `before`. Returns how many.
    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64>;
}

/// The `admin_two_factor` and `admin_recovery_codes` tables.
#[async_trait]
pub trait TwoFactorRepository: Send + Sync {
    async fn find(&self, admin_id: Uuid) -> AppResult<Option<TwoFactor>>;
    /// Stores a new secret waiting for its first code. Leaves an enabled
    /// one untouched and returns `false`.
    async fn save_pending(&self, two_factor: &TwoFactor) -> AppResult<bool>;
    /// Turns a pending secret on, recording the step of its first code.
    async fn enable(&self, admin_id: Uuid, at: DateTime<Utc>, step: i64) -> AppResult<bool>;
    /// Records an accepted code's step, only if it is newer than the last
    /// one. `false` when the code was already used (replay or race).
    async fn use_step(&self, admin_id: Uuid, step: i64) -> AppResult<bool>;
    /// Removes the secret and every recovery code.
    async fn delete(&self, admin_id: Uuid) -> AppResult<()>;
    /// Replaces every recovery code with these hashes.
    async fn replace_recovery_codes(&self, admin_id: Uuid, hashes: &[[u8; 32]]) -> AppResult<()>;
    /// Marks an unused recovery code used. `false` when none matches.
    async fn use_recovery_code(
        &self,
        admin_id: Uuid,
        hash: &[u8; 32],
        at: DateTime<Utc>,
    ) -> AppResult<bool>;
    async fn recovery_codes_left(&self, admin_id: Uuid) -> AppResult<u64>;
}
