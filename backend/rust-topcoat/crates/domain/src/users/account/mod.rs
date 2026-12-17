//! App users signing in to the KMP app through this backend: email and
//! password, emailed codes, rotating refresh tokens, sign out and account
//! deletion. Docs: `docs/features/app-auth.md`.

mod cleanup;
pub(crate) mod emails;
mod history;
mod identity;
mod model;
mod profile;
mod repository;
mod service;

pub use cleanup::{CleanupAppTokens, TOKENS_CLEANUP, TOKENS_CLEANUP_HOURLY};
pub use emails::EMAILS;
pub use history::{
    SIGN_IN_HISTORY_DAYS, SIGN_IN_HISTORY_SHOWN, SignInEvent, SignInHistoryRepository, SignInMeta,
    SignInMethod,
};
pub use identity::{IdTokenVerifier, IdentityProvider, VerifiedIdentity};
pub use model::{
    ACCESS_TOKEN_MINUTES, AccountCredentials, AccountOverview, CODE_ATTEMPTS, CODE_MINUTES,
    EmailCode, IssuedTokens, MIN_PASSWORD_CHARS, REFRESH_TOKEN_DAYS, SIGN_UP_CLOSED_MESSAGE,
    SUSPENDED_MESSAGE, SignUp, TokenPair,
};
pub use profile::Profile;
pub use repository::{AccountRepository, AppCodeRepository, AppTokenRepository};
pub use service::{AccountDeps, AccountService};
