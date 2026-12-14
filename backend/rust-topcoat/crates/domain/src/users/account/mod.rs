//! App users signing in to the KMP app through this backend: email and
//! password, emailed codes, rotating refresh tokens, sign out and account
//! deletion. Docs: `docs/features/app-auth.md`.

mod cleanup;
mod emails;
mod identity;
mod model;
mod repository;
mod service;

pub use cleanup::{CleanupAppTokens, TOKENS_CLEANUP, TOKENS_CLEANUP_HOURLY};
pub use identity::{IdTokenVerifier, IdentityProvider, VerifiedIdentity};
pub use model::{
    ACCESS_TOKEN_MINUTES, AccountCredentials, CODE_ATTEMPTS, CODE_MINUTES, EmailCode, IssuedTokens,
    MIN_PASSWORD_CHARS, REFRESH_TOKEN_DAYS, SIGN_UP_CLOSED_MESSAGE, SUSPENDED_MESSAGE, SignUp,
    TokenPair,
};
pub use repository::{AccountRepository, AppCodeRepository, AppTokenRepository};
pub use service::{AccountDeps, AccountService};
