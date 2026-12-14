use std::{fmt, str::FromStr};

use app_core::{
    error::{AppError, AppResult, Validator},
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{
    access::Role,
    shared::{Actor, Email},
};

/// Whether an admin account may sign in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminStatus {
    /// Registered, waiting for an existing admin to approve.
    Pending,
    Active,
    Disabled,
}

impl AdminStatus {
    pub const ALL: [Self; 3] = [Self::Pending, Self::Active, Self::Disabled];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Disabled => "disabled",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending approval",
            Self::Active => "Active",
            Self::Disabled => "Disabled",
        }
    }
}

impl FromStr for AdminStatus {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown admin status `{value}`")))
    }
}

impl fmt::Display for AdminStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admin {
    pub id: Uuid,
    pub email: Email,
    pub name: String,
    /// Loaded with the admin, so a role change applies on the next request.
    pub role: Role,
    pub status: AdminStatus,
    pub created_at: DateTime<Utc>,
}

impl Admin {
    #[must_use]
    pub fn actor(&self) -> Actor {
        Actor {
            admin_id: self.id,
            email: self.email.as_str().to_owned(),
            role_name: self.role.name.clone(),
            permissions: self.role.permissions.clone(),
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.status == AdminStatus::Active
    }
}

impl Keyed for Admin {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// An admin together with the stored password hash. Only used while signing in.
#[derive(Clone)]
pub struct AdminCredentials {
    pub admin: Admin,
    pub password_hash: String,
}

impl fmt::Debug for AdminCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdminCredentials")
            .field("admin", &self.admin)
            .field("password_hash", &"<redacted>")
            .finish()
    }
}

/// The SHA-256 hash of a session token. The raw token is never stored.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionKey(pub [u8; 32]);

impl fmt::Debug for SessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionKey(<redacted>)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSession {
    pub key: SessionKey,
    pub admin_id: Uuid,
    pub expires_at: DateTime<Utc>,
}

/// A new password and its confirmation, checked against the password policy.
#[derive(Debug, Clone)]
pub struct NewPassword<'a> {
    pub password: &'a str,
    pub confirmation: &'a str,
}

pub const MIN_PASSWORD_CHARS: usize = 12;
const MAX_PASSWORD_CHARS: usize = 128;

impl NewPassword<'_> {
    /// Length is what matters most (NIST SP 800-63B); no composition rules.
    pub fn validate(&self) -> AppResult<()> {
        let length = self.password.chars().count();
        let mut rules = Validator::new();
        rules
            .check(
                length >= MIN_PASSWORD_CHARS,
                "password",
                "Use at least 12 characters.",
            )
            .check(
                length <= MAX_PASSWORD_CHARS,
                "password",
                "Use at most 128 characters.",
            )
            .check(
                self.password == self.confirmation,
                "password_confirmation",
                "The passwords do not match.",
            );
        rules.finish()
    }
}

/// What a one-time token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenPurpose {
    /// A 6-digit code emailed for password-less sign-in.
    LoginCode,
    /// A link emailed to choose a new password.
    PasswordReset,
    /// Held in a cookie between a correct password and the authenticator code.
    SecondStep,
}

impl TokenPurpose {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LoginCode => "login_code",
            Self::PasswordReset => "password_reset",
            Self::SecondStep => "second_step",
        }
    }
}

impl FromStr for TokenPurpose {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "login_code" => Ok(Self::LoginCode),
            "second_step" => Ok(Self::SecondStep),
            "password_reset" => Ok(Self::PasswordReset),
            other => Err(AppError::internal(format!(
                "unknown token purpose `{other}`"
            ))),
        }
    }
}

/// A single-use secret sent by email. Only its SHA-256 hash is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneTimeToken {
    pub id: Uuid,
    pub admin_id: Uuid,
    pub purpose: TokenPurpose,
    pub hash: [u8; 32],
    pub expires_at: DateTime<Utc>,
    /// Wrong guesses so far (login codes only).
    pub failed_attempts: u32,
}

/// Input for a registration request.
#[derive(Debug, Clone)]
pub struct Registration<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub password: NewPassword<'a>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_policy_checks_length_and_confirmation() {
        let short = NewPassword {
            password: "short",
            confirmation: "short",
        };
        let mismatch = NewPassword {
            password: "long enough password",
            confirmation: "different password!",
        };
        let good = NewPassword {
            password: "long enough password",
            confirmation: "long enough password",
        };

        assert!(short.validate().is_err());
        let Err(AppError::Validation(fields)) = mismatch.validate() else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("password_confirmation"));
        assert!(good.validate().is_ok());
    }
}

/// An admin's authenticator-app secret.
#[derive(Clone, PartialEq, Eq)]
pub struct TwoFactor {
    pub admin_id: Uuid,
    pub secret: Vec<u8>,
    /// `None` while set-up waits for the first code.
    pub enabled_at: Option<DateTime<Utc>>,
    pub last_used_step: Option<i64>,
    pub created_at: DateTime<Utc>,
}

impl fmt::Debug for TwoFactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TwoFactor")
            .field("admin_id", &self.admin_id)
            .field("secret", &"<redacted>")
            .field("enabled_at", &self.enabled_at)
            .field("last_used_step", &self.last_used_step)
            .finish_non_exhaustive()
    }
}
