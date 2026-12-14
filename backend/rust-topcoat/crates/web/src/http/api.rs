//! JSON responses for the KMP app, in the shape its `ApiEnvelope` expects:
//! `{"data": ..., "error": null}` or `{"data": null, "error": {"code", "message", "fields"?}}`.

use app_core::error::{AppError, FieldErrors};
use serde::Serialize;
use topcoat::router::{StatusCode, content::Json};

#[derive(Debug, Serialize)]
pub struct Envelope<T: Serialize> {
    pub data: Option<T>,
    pub error: Option<ErrorBody>,
}

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<FieldErrors>,
}

impl<T: Serialize> Envelope<T> {
    pub fn data(data: T) -> Json<Self> {
        Json(Self {
            data: Some(data),
            error: None,
        })
    }
}

/// An API error response: status code plus the error envelope.
pub type ApiError = (StatusCode, Json<Envelope<()>>);
pub type ApiResult<T> = Result<Json<Envelope<T>>, ApiError>;

impl From<AppError> for Envelope<()> {
    fn from(error: AppError) -> Self {
        if let AppError::Internal(detail) = &error {
            tracing::error!(error = %detail, "api request failed");
        }
        let message = error.public_message();
        let code = error.code();
        let fields = match error {
            AppError::Validation(fields) => Some(fields),
            _ => None,
        };
        Self {
            data: None,
            error: Some(ErrorBody {
                code,
                message,
                fields,
            }),
        }
    }
}

#[must_use]
pub fn status_for(error: &AppError) -> StatusCode {
    match error {
        AppError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
        AppError::NotFound => StatusCode::NOT_FOUND,
        AppError::Conflict(_) => StatusCode::CONFLICT,
        AppError::Unauthorized => StatusCode::UNAUTHORIZED,
        AppError::Forbidden => StatusCode::FORBIDDEN,
        AppError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Converts a domain error into an [`ApiError`].
pub fn api_error(error: AppError) -> ApiError {
    (status_for(&error), Json(Envelope::from(error)))
}
