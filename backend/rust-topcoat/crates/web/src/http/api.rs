//! JSON responses for the KMP app, in the shape its `ApiEnvelope` expects:
//! `{"data": ..., "error": null}` or `{"data": null, "error": {"code", "message", "fields"?}}`.

use app_core::error::{AppError, FieldErrors};
use schemars::JsonSchema;
use serde::Serialize;
use topcoat::router::{StatusCode, content::Json};

#[derive(Debug, Serialize, JsonSchema)]
pub struct Envelope<T: Serialize> {
    pub data: Option<T>,
    pub error: Option<ErrorBody>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "ApiError")]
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

/// Parses a JSON request body, or a `400 bad_request` envelope.
pub fn json_body<T: serde::de::DeserializeOwned>(body: &str) -> Result<T, ApiError> {
    serde_json::from_str(body).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            Json(Envelope {
                data: None,
                error: Some(ErrorBody {
                    code: "bad_request",
                    message: format!("The request body is not valid JSON for this call: {error}"),
                    fields: None,
                }),
            }),
        )
    })
}

/// An error envelope with its own code and message.
pub fn api_error_with(status: StatusCode, code: &'static str, message: &str) -> ApiError {
    (
        status,
        Json(Envelope {
            data: None,
            error: Some(ErrorBody {
                code,
                message: message.to_owned(),
                fields: None,
            }),
        }),
    )
}

/// The token of an `Authorization: Bearer <token>` header.
#[must_use]
pub fn bearer_token(cx: &topcoat::context::Cx) -> Option<&str> {
    let value = topcoat::router::request::headers(cx)
        .get(topcoat::router::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let (scheme, token) = value.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

/// The install making the call, from `X-Installation-Id`: the UUID the app
/// sent to `POST /api/v1/devices`. `None` without the header; a `422` when it
/// is not a UUID.
pub fn installation_id(cx: &topcoat::context::Cx) -> Result<Option<uuid::Uuid>, ApiError> {
    topcoat::router::request::headers(cx)
        .get("x-installation-id")
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|id| uuid::Uuid::parse_str(id.trim()).ok())
                .ok_or_else(|| {
                    api_error(AppError::field(
                        "installationId",
                        "X-Installation-Id must be the install's UUID.",
                    ))
                })
        })
        .transpose()
}
