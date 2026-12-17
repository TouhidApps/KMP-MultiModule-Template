use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    identity::IdentityProvider,
    model::{AccountCredentials, EmailCode, TokenPair},
};
use crate::users::AppUser;

/// App users as accounts: sign-up, credentials, deletion.
#[async_trait]
pub trait AccountRepository: Send + Sync {
    /// `email` is already lower case.
    async fn find_credentials(&self, email: &str) -> AppResult<Option<AccountCredentials>>;
    async fn find_credentials_by_id(&self, id: Uuid) -> AppResult<Option<AccountCredentials>>;
    /// Fails with `conflict` when the email is taken.
    async fn create(&self, user: &AppUser, password_hash: Option<&str>) -> AppResult<()>;
    /// The account linked to a provider's user id.
    async fn find_by_identity(
        &self,
        provider: IdentityProvider,
        subject: &str,
    ) -> AppResult<Option<AccountCredentials>>;
    /// Links a provider's user id to an account. Linking the same pair again
    /// does nothing.
    async fn link_identity(
        &self,
        user_id: Uuid,
        provider: IdentityProvider,
        subject: &str,
        at: DateTime<Utc>,
    ) -> AppResult<()>;
    /// The providers linked to the account, in `IdentityProvider::ALL` order.
    async fn identities(&self, user_id: Uuid) -> AppResult<Vec<IdentityProvider>>;
    /// Sets `last_sign_in_at`.
    async fn record_sign_in(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
    /// Deletes the account and, through the database, its tokens. `false`
    /// when it did not exist.
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
    /// `None` clears the name.
    async fn update_name(&self, id: Uuid, name: Option<&str>) -> AppResult<()>;
    async fn update_password(&self, id: Uuid, password_hash: &str) -> AppResult<()>;
    /// `email` is already lower case. Fails with `conflict` when it is taken.
    async fn update_email(&self, id: Uuid, email: &str) -> AppResult<()>;
    /// The profile photo (a file in `files`).
    async fn photo(&self, id: Uuid) -> AppResult<Option<Uuid>>;
    /// Sets or clears the photo and returns the one it replaced.
    async fn set_photo(&self, id: Uuid, file_id: Option<Uuid>) -> AppResult<Option<Uuid>>;
}

/// The `app_user_tokens` table.
#[async_trait]
pub trait AppTokenRepository: Send + Sync {
    async fn insert(&self, pair: &TokenPair) -> AppResult<()>;
    /// A pair whose access token is unexpired at `now` and not revoked.
    async fn find_by_access(
        &self,
        hash: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<TokenPair>>;
    /// A pair by refresh token, in any state: the caller decides.
    async fn find_by_refresh(&self, hash: &[u8; 32]) -> AppResult<Option<TokenPair>>;
    /// Marks the refresh token spent. `false` when it already was or the
    /// pair is revoked: only one of two racing refreshes wins.
    async fn mark_used(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool>;
    async fn revoke_family(&self, family_id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
    async fn revoke_user(&self, user_id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
    /// Every sign-in of the user except the family `keep` (this device).
    async fn revoke_user_except(
        &self,
        user_id: Uuid,
        keep: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()>;
    /// Families of `user_id` with a pair that is unspent, unrevoked and whose
    /// refresh token works at `now`.
    async fn count_active_families(&self, user_id: Uuid, now: DateTime<Utc>) -> AppResult<u64>;
    /// Removes pairs whose refresh token expired before `before`.
    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64>;
}

/// The `app_user_codes` table: emailed sign-in codes.
#[async_trait]
pub trait AppCodeRepository: Send + Sync {
    async fn insert(&self, code: &EmailCode) -> AppResult<()>;
    /// The newest unused, unexpired code for `email`.
    async fn latest_active(&self, email: &str, now: DateTime<Utc>) -> AppResult<Option<EmailCode>>;
    async fn record_failed_attempt(&self, id: Uuid) -> AppResult<()>;
    /// `false` when it was already used.
    async fn consume(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<bool>;
    /// Invalidates every unused code for `email`.
    async fn revoke_all(&self, email: &str, at: DateTime<Utc>) -> AppResult<()>;
    async fn delete_expired(&self, before: DateTime<Utc>) -> AppResult<u64>;
}
