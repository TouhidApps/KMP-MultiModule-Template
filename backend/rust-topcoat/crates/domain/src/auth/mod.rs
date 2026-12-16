//! Admin accounts: password and email-code sign-in, sessions, password reset
//! self-service registration and each admin's own profile.
//!
//! The web layer owns the session *token* (an `HttpOnly` cookie managed by
//! Topcoat). This module only ever sees its SHA-256 hash, a [`SessionKey`].
//! Codes and reset links are stored the same way: as hashes only.

mod deps;
mod email_code;
pub(crate) mod emails;
mod model;
mod password;
mod password_reset;
mod profile;
mod registration;
mod repository;
mod service;
mod throttle;
pub mod totp;
mod two_factor;

pub use deps::AuthDeps;
pub use email_code::{CODE_TTL_MINUTES, EmailCodeService};
pub use emails::EMAILS;
pub use model::{
    Admin, AdminCredentials, AdminSession, AdminStatus, MIN_PASSWORD_CHARS, NewPassword,
    OneTimeToken, Registration, SessionKey, TokenPurpose, TwoFactor,
};
pub use password::PasswordHasher;
pub use password_reset::PasswordResetService;
pub use profile::ProfileService;
pub use registration::RegistrationService;
pub use repository::{
    AdminRepository, OneTimeTokenRepository, SessionRepository, TwoFactorRepository,
};
pub use service::AuthService;
pub use throttle::LoginThrottle;
pub use two_factor::{
    RECOVERY_CODES, SECOND_STEP_MINUTES, TwoFactorService, TwoFactorSetup, TwoFactorStatus,
};
