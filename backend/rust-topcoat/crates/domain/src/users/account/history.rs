//! Sign-in history: one row each time an app user signs in (a new sign-in,
//! not a token refresh), shown to admins on the user's page. Kept for
//! [`SIGN_IN_HISTORY_DAYS`], then deleted by the hourly cleanup job.

use std::{fmt, str::FromStr};

use app_core::error::{AppError, AppResult};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::identity::IdentityProvider;

/// How long sign-in rows are kept. IP addresses are personal data: keep no
/// more than needed to spot account misuse.
pub const SIGN_IN_HISTORY_DAYS: i64 = 90;
/// Rows shown on the user's page.
pub const SIGN_IN_HISTORY_SHOWN: u32 = 20;
const MAX_USER_AGENT_CHARS: usize = 300;

/// How the user signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    /// A new account with a password.
    Register,
    Password,
    /// An emailed code (also creates the account on first use).
    EmailCode,
    Google,
    Apple,
}

impl SignInMethod {
    pub const ALL: [Self; 5] = [
        Self::Register,
        Self::Password,
        Self::EmailCode,
        Self::Google,
        Self::Apple,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::Password => "password",
            Self::EmailCode => "email_code",
            Self::Google => "google",
            Self::Apple => "apple",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Register => "Created the account",
            Self::Password => "Password",
            Self::EmailCode => "Emailed code",
            Self::Google => "Google",
            Self::Apple => "Apple",
        }
    }
}

impl From<IdentityProvider> for SignInMethod {
    fn from(provider: IdentityProvider) -> Self {
        match provider {
            IdentityProvider::Google => Self::Google,
            IdentityProvider::Apple => Self::Apple,
        }
    }
}

impl FromStr for SignInMethod {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|method| method.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown sign-in method `{value}`")))
    }
}

impl fmt::Display for SignInMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where a sign-in came from, as the web layer saw the request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignInMeta {
    /// The client's address (`client_ip`, which honours `TRUSTED_PROXIES`).
    pub ip: Option<String>,
    /// The `User-Agent` header, cut to 300 characters.
    pub user_agent: Option<String>,
    /// The `Accept-Language` header: the language of emails about this
    /// sign-in. Not stored.
    pub language: String,
}

impl SignInMeta {
    /// Trims both values, drops empty ones and cuts a long user agent.
    #[must_use]
    pub fn new(ip: Option<String>, user_agent: Option<&str>) -> Self {
        let user_agent = user_agent
            .map(str::trim)
            .filter(|agent| !agent.is_empty())
            .map(|agent| agent.chars().take(MAX_USER_AGENT_CHARS).collect());
        Self {
            ip: ip.filter(|ip| !ip.is_empty()),
            user_agent,
            language: String::new(),
        }
    }

    #[must_use]
    pub fn with_language(mut self, accept_language: &str) -> Self {
        accept_language.clone_into(&mut self.language);
        self
    }
}

/// One sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInEvent {
    pub id: Uuid,
    pub user_id: Uuid,
    pub method: SignInMethod,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub at: DateTime<Utc>,
}

/// The `app_user_sign_ins` table.
#[async_trait]
pub trait SignInHistoryRepository: Send + Sync {
    async fn record(&self, event: &SignInEvent) -> AppResult<()>;
    /// Newest first, at most `limit`.
    async fn for_user(&self, user_id: Uuid, limit: u32) -> AppResult<Vec<SignInEvent>>;
    /// Removes rows older than `before`.
    async fn delete_before(&self, before: DateTime<Utc>) -> AppResult<u64>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_round_trip_through_their_stored_value() {
        for method in SignInMethod::ALL {
            assert_eq!(method.as_str().parse::<SignInMethod>().unwrap(), method);
        }
    }

    #[test]
    fn meta_drops_empty_values_and_cuts_long_agents() {
        let long = "a".repeat(500);

        let empty = SignInMeta::new(Some(String::new()), Some("  "));
        let cut = SignInMeta::new(Some("203.0.113.9".into()), Some(&long));

        assert_eq!(empty, SignInMeta::default());
        assert_eq!(cut.ip.as_deref(), Some("203.0.113.9"));
        assert_eq!(cut.user_agent.unwrap().chars().count(), 300);
    }
}
