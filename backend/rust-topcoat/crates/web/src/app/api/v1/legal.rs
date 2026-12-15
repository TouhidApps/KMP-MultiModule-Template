//! The Privacy policy and Terms for the KMP app (`kmp-legal-consent`).
//!
//! - `GET /legal/{type}?locale=`: the version in effect (public).
//! - `GET /legal/status?locale=`: what the signed-in user must accept.
//! - `POST /legal/acceptances`: record that they accepted.
//!
//! Docs: `docs/features/legal.md`.

pub mod acceptances;
pub mod doc_type;
pub mod status;

use app_core::error::AppError;
use app_domain::legal::NOT_CURRENT;
use topcoat::router::StatusCode;

use crate::http::{ApiError, api_error, api_error_with};

/// `409 legal_version_not_current` for a stale version; the rest as usual.
pub(crate) fn legal_api_error(error: AppError) -> ApiError {
    match error {
        AppError::Conflict(message) if message == NOT_CURRENT => api_error_with(
            StatusCode::CONFLICT,
            "legal_version_not_current",
            NOT_CURRENT,
        ),
        other => api_error(other),
    }
}
