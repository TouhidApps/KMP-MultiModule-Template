//! `POST /api/v1/app-errors`: errors and crashes the app reports, up to 20
//! in one call, signed in or not.
//!
//! ```json
//! {"errors": [{"platform": "android", "appVersion": "1.2.0", "build": 12,
//!   "osVersion": "16", "model": "Pixel 9", "occurredAt": "2026-10-28T06:30:00Z",
//!   "fatal": false, "tag": "profile.data", "message": "save failed",
//!   "exceptionClass": "SerializationException", "stackTrace": "…", "screen": "profile"}]}
//! ```
//!
//! - Only `platform` and one of `message` and `exceptionClass` are needed;
//!   errors without them are skipped, odd values are cut or left out.
//! - `X-Installation-Id` is used for the limits and not stored.
//! - Answers `202` with `{"accepted": 1, "enabled": true}`. With
//!   `enabled: false` the app sends nothing more until its next start.
//!   `429` after 60 calls an hour from one install or 600 from one address.
//!
//! Docs: `docs/features/app-errors.md`.

use app_domain::app_errors::{ErrorInput, ErrorSender};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        BodyLimit, StatusCode,
        request::client_ip,
        response::{IntoResponse, Response},
        route,
    },
};

use super::auth::no_store;
use crate::openapi::Operation;
use crate::{
    http::{api_error, installation_id, json_body},
    state::state,
};

/// 20 errors with a message and a stack trace each.
const MAX_BODY_BYTES: usize = 512 * 1024;

#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "AppErrorsRequest")]
struct Body {
    errors: Vec<ErrorBody>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
#[schemars(rename = "AppErrorReport")]
struct ErrorBody {
    platform: String,
    app_version: String,
    build: Option<u32>,
    os_version: Option<String>,
    model: Option<String>,
    /// RFC 3339. An unreadable time counts as now.
    occurred_at: Option<String>,
    fatal: bool,
    tag: Option<String>,
    message: String,
    exception_class: Option<String>,
    stack_trace: Option<String>,
    screen: Option<String>,
}

impl From<ErrorBody> for ErrorInput {
    fn from(body: ErrorBody) -> Self {
        Self {
            platform: body.platform,
            app_version: body.app_version,
            build: body.build,
            os_version: body.os_version,
            model: body.model,
            occurred_at: body
                .occurred_at
                .and_then(|at| DateTime::parse_from_rfc3339(&at).ok())
                .map(|at| at.with_timezone(&Utc)),
            fatal: body.fatal,
            tag: body.tag,
            message: body.message,
            exception_class: body.exception_class,
            stack_trace: body.stack_trace,
            screen: body.screen,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "AppErrorsRecorded")]
struct RecordedDto {
    accepted: usize,
    enabled: bool,
}

#[route(POST, with(BodyLimit::max(MAX_BODY_BYTES)))]
pub async fn report(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: Body = json_body(&body)?;
        let sender = ErrorSender {
            installation_id: installation_id(cx)?,
            address: client_ip(cx).map(|ip| ip.to_string()),
        };
        state(cx)
            .app_errors
            .record(&sender, body.errors.into_iter().map(Into::into).collect())
            .await
            .map_err(api_error)
    }
    .await;
    match result {
        Ok(recorded) => no_store(
            cx,
            StatusCode::ACCEPTED,
            RecordedDto {
                accepted: recorded.accepted,
                enabled: recorded.enabled,
            },
        ),
        Err(error) => error.into_response(cx),
    }
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::post("/api/v1/app-errors", "telemetry", "Report errors and crashes")
            .describe("Up to 20 in one call, signed in or not. Errors without `platform`, or without both `message` and `exceptionClass`, are skipped. With `enabled: false` the app sends nothing more until its next start.")
            .installation_id("Used for the limits, not stored.")
            .json_body::<Body>()
            .answers::<RecordedDto>(202),
    ]
}
