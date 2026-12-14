//! Sign-in with Google and Apple: the app sends the provider's ID token, an
//! [`IdTokenVerifier`] checks it, and the account is found by the provider's
//! user id (`subject`), or linked by verified email, or created.

use std::{fmt, str::FromStr};

use app_core::error::{AppError, AppResult};
use async_trait::async_trait;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdentityProvider {
    Google,
    Apple,
}

impl IdentityProvider {
    pub const ALL: [Self; 2] = [Self::Google, Self::Apple];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Apple => "apple",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Apple => "Apple",
        }
    }
}

impl FromStr for IdentityProvider {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown identity provider `{value}`")))
    }
}

impl fmt::Display for IdentityProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Who a checked ID token says the person is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedIdentity {
    pub provider: IdentityProvider,
    /// The provider's stable user id (`sub`).
    pub subject: String,
    /// Lower case. Apple may give a private relay address.
    pub email: Option<String>,
    pub email_verified: bool,
    /// Google gives it in the token; Apple only to the app, once.
    pub name: Option<String>,
}

/// Checks ID tokens: signature against the provider's keys, issuer,
/// audience (this app's client ids), expiry and nonce.
#[async_trait]
pub trait IdTokenVerifier: Send + Sync {
    /// `false` when no client id is configured for `provider`.
    fn is_enabled(&self, provider: IdentityProvider) -> bool;

    /// `Unauthorized` for any token that does not check out. `nonce` is the
    /// raw value the app generated; the token may hold it or its SHA-256 hex
    /// (Apple's convention).
    async fn verify(
        &self,
        provider: IdentityProvider,
        id_token: &str,
        nonce: Option<&str>,
    ) -> AppResult<VerifiedIdentity>;
}
