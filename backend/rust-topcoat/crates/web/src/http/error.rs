use app_core::error::AppError;
use topcoat::router::error::{
    bad_request, forbidden, internal_server_error, not_found, too_many_requests, unauthorized,
};

const RETRY_AFTER_SECS: u64 = 60;

/// Maps a domain error to Topcoat's router errors for HTML pages.
///
/// Internal errors are logged here and reach the client only as a plain 500.
#[must_use]
pub fn to_http(error: AppError) -> topcoat::Error {
    match error {
        AppError::NotFound => not_found().into(),
        AppError::Unauthorized => unauthorized().into(),
        AppError::Forbidden => forbidden().into(),
        AppError::RateLimited => too_many_requests(RETRY_AFTER_SECS).into(),
        AppError::Validation(_) | AppError::Conflict(_) => {
            bad_request(error.public_message()).into()
        }
        AppError::Internal(ref detail) => {
            tracing::error!(error = %detail, "request failed");
            internal_server_error(error).into()
        }
    }
}

/// `result.or_http()?` instead of `result.map_err(to_http)?`.
pub trait ResultExt<T> {
    fn or_http(self) -> topcoat::Result<T>;
}

impl<T> ResultExt<T> for Result<T, AppError> {
    fn or_http(self) -> topcoat::Result<T> {
        self.map_err(to_http)
    }
}
