//! One error type for the whole application.
//!
//! Errors are values inside the core and domain. They become an HTTP response
//! in exactly one place, the web crate's error mapper, which turns
//! [`AppError::code`] into the shared API error body
//! (`{"code": "...", "message": "...", "fields": {...}}`) or an HTML alert.

use std::collections::BTreeMap;

/// Field name → list of human-readable messages, for `validation_error`.
pub type FieldErrors = BTreeMap<String, Vec<String>>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("validation failed")]
    Validation(FieldErrors),
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden")]
    Forbidden,
    #[error("too many requests")]
    RateLimited,
    /// Anything unexpected. The message is logged, never shown to the client.
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    /// The stable error code from the API contract.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation_error",
            Self::NotFound => "not_found",
            Self::Conflict(_) => "conflict",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::RateLimited => "too_many_requests",
            Self::Internal(_) => "internal",
        }
    }

    /// A message that is safe to show to a client.
    #[must_use]
    pub fn public_message(&self) -> String {
        match self {
            Self::Validation(_) => "Please check the highlighted fields.".into(),
            Self::NotFound => "The requested resource was not found.".into(),
            Self::Conflict(message) => message.clone(),
            Self::Unauthorized => "Please sign in.".into(),
            Self::Forbidden => "You do not have permission to do this.".into(),
            Self::RateLimited => "Too many attempts. Please wait and try again.".into(),
            Self::Internal(_) => "Something went wrong. Please try again.".into(),
        }
    }

    /// Builds a validation error for a single field.
    #[must_use]
    pub fn field(name: &str, message: &str) -> Self {
        let mut fields = FieldErrors::new();
        fields.insert(name.to_owned(), vec![message.to_owned()]);
        Self::Validation(fields)
    }

    pub fn internal(error: impl std::fmt::Display) -> Self {
        Self::Internal(error.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// Collects field errors while validating input, then fails once with all of them.
#[derive(Debug, Default)]
pub struct Validator {
    fields: FieldErrors,
}

impl Validator {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `message` for `field` when `is_valid` is false.
    pub fn check(&mut self, is_valid: bool, field: &str, message: &str) -> &mut Self {
        if !is_valid {
            self.fields
                .entry(field.to_owned())
                .or_default()
                .push(message.to_owned());
        }
        self
    }

    pub fn finish(self) -> AppResult<()> {
        if self.fields.is_empty() {
            Ok(())
        } else {
            Err(AppError::Validation(self.fields))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_the_api_contract() {
        assert_eq!(
            AppError::field("email", "required").code(),
            "validation_error"
        );
        assert_eq!(AppError::NotFound.code(), "not_found");
        assert_eq!(AppError::Conflict("x".into()).code(), "conflict");
        assert_eq!(AppError::Unauthorized.code(), "unauthorized");
        assert_eq!(AppError::Forbidden.code(), "forbidden");
        assert_eq!(AppError::RateLimited.code(), "too_many_requests");
        assert_eq!(AppError::internal("db down").code(), "internal");
    }

    #[test]
    fn internal_details_are_never_public() {
        let error = AppError::internal("password column missing");
        assert!(!error.public_message().contains("password"));
    }

    #[test]
    fn validator_collects_every_failed_rule() {
        let mut validator = Validator::new();
        validator
            .check(false, "email", "Email is required.")
            .check(false, "email", "Email is invalid.")
            .check(true, "name", "unused");

        let Err(AppError::Validation(fields)) = validator.finish() else {
            panic!("expected a validation error");
        };
        assert_eq!(fields["email"].len(), 2);
        assert!(!fields.contains_key("name"));
    }

    #[test]
    fn validator_passes_when_all_rules_hold() {
        let mut validator = Validator::new();
        validator.check(true, "email", "unused");
        assert!(validator.finish().is_ok());
    }
}
