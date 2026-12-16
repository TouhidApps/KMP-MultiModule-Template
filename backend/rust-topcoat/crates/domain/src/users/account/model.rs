use std::fmt;

use app_core::error::{AppResult, Validator};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::users::AppUser;

/// How long an access token works. Short, so a leaked one expires soon.
pub const ACCESS_TOKEN_MINUTES: i64 = 15;
/// How long a refresh token works if unused. Each use replaces it.
pub const REFRESH_TOKEN_DAYS: i64 = 30;
/// How long an emailed sign-in code works.
pub const CODE_MINUTES: i64 = 10;
/// Wrong guesses allowed per code.
pub const CODE_ATTEMPTS: u32 = 5;

/// Shown to a suspended user who signs in (`AppError::Forbidden`).
pub const SUSPENDED_MESSAGE: &str = "This account is suspended. Contact support.";

/// Shown when an admin turned off new sign-ups (`users.sign_up`). Returned
/// as `AppError::Conflict` with exactly this text; the API maps it to
/// `403 sign_up_closed`.
pub const SIGN_UP_CLOSED_MESSAGE: &str = "New sign-ups are closed for now. Please try again later.";

pub const MIN_PASSWORD_CHARS: usize = 8;
const MAX_PASSWORD_CHARS: usize = 128;
const MAX_NAME_CHARS: usize = 100;

/// How an account signs in, for the admin's user page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountOverview {
    pub has_password: bool,
    /// Linked Google or Apple accounts.
    pub providers: Vec<super::identity::IdentityProvider>,
    /// Sign-ins whose refresh token still works: roughly, signed-in devices.
    pub signed_in_devices: u64,
}

/// An app user with their password hash, only while signing in.
#[derive(Clone)]
pub struct AccountCredentials {
    pub user: AppUser,
    /// `None` for accounts that only sign in with email codes.
    pub password_hash: Option<String>,
}

impl fmt::Debug for AccountCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountCredentials")
            .field("user", &self.user)
            .field(
                "password_hash",
                &self.password_hash.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

/// One access + refresh token pair. Only hashes are stored. A *family* is
/// every pair that came from one sign-in through refreshes: reusing a spent
/// refresh token revokes the whole family (it was probably stolen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenPair {
    pub id: Uuid,
    pub user_id: Uuid,
    pub family_id: Uuid,
    pub access_hash: [u8; 32],
    pub refresh_hash: [u8; 32],
    pub access_expires_at: DateTime<Utc>,
    pub refresh_expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    /// When its refresh token was exchanged for the next pair.
    pub used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// What the app receives after signing in or refreshing.
#[derive(Clone, PartialEq, Eq)]
pub struct IssuedTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub access_expires_at: DateTime<Utc>,
    pub user: AppUser,
    /// This is the first sign-in of a new account.
    pub new_account: bool,
}

impl fmt::Debug for IssuedTokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IssuedTokens")
            .field("user", &self.user)
            .field("access_expires_at", &self.access_expires_at)
            .finish_non_exhaustive()
    }
}

/// An emailed sign-in code, stored as a hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailCode {
    pub id: Uuid,
    pub email: String,
    pub hash: [u8; 32],
    pub expires_at: DateTime<Utc>,
    pub failed_attempts: u32,
}

/// What the app sends to create an account with a password.
#[derive(Debug, Clone)]
pub struct SignUp<'a> {
    pub email: &'a str,
    pub password: &'a str,
    pub name: Option<&'a str>,
}

impl SignUp<'_> {
    pub fn validate_password(password: &str) -> AppResult<()> {
        let length = password.chars().count();
        let mut rules = Validator::new();
        rules
            .check(
                length >= MIN_PASSWORD_CHARS,
                "password",
                "Use at least 8 characters.",
            )
            .check(
                length <= MAX_PASSWORD_CHARS,
                "password",
                "Use at most 128 characters.",
            );
        rules.finish()
    }

    /// The trimmed name, or `None` when empty.
    pub fn clean_name(name: Option<&str>) -> AppResult<Option<String>> {
        let name = name.map(str::trim).filter(|name| !name.is_empty());
        let mut rules = Validator::new();
        rules.check(
            name.is_none_or(|name| name.chars().count() <= MAX_NAME_CHARS),
            "name",
            "Use at most 100 characters.",
        );
        rules.finish()?;
        Ok(name.map(str::to_owned))
    }
}
