//! `POST /api/v1/legal/acceptances` (bearer token): the user accepted.
//!
//! ```json
//! { "versionIds": ["…"], "source": "signup", "locale": "bn", "platform": "android", "appBuild": 15 }
//! ```
//! → `201 {"accepted": 2}`. Each id must be a version in effect, else
//! `409 legal_version_not_current` (reload the status, show the new text).
//! Accepting a version twice is fine.

use app_core::error::AppError;
use app_domain::{
    app_status::Platform,
    legal::{AcceptRequest, AcceptanceSource},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        response::{IntoResponse, Response},
        route,
    },
};
use uuid::Uuid;

use super::legal_api_error;
use crate::openapi::{Auth, Operation};
use crate::{
    app::api::v1::{auth::no_store, me::signed_in_user},
    http::{ApiError, api_error, json_body},
    state::state,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct AcceptBody {
    #[serde(default)]
    version_ids: Vec<String>,
    #[serde(default)]
    source: String,
    #[serde(default)]
    locale: String,
    #[serde(default)]
    platform: String,
    app_build: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct AcceptedDto {
    accepted: usize,
}

fn to_request(body: AcceptBody) -> Result<AcceptRequest, AppError> {
    let version_ids = body
        .version_ids
        .iter()
        .map(|id| {
            Uuid::parse_str(id)
                .map_err(|_| AppError::field("versionIds", "Send version ids from the status."))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(AcceptRequest {
        version_ids,
        source: body.source.parse::<AcceptanceSource>()?,
        locale: body.locale,
        platform: body.platform.parse::<Platform>()?,
        app_build: body.app_build,
    })
}

#[route(POST)]
pub async fn accept(cx: &Cx, body: String) -> Result<Response> {
    let result: Result<usize, ApiError> = async {
        let user = signed_in_user(cx).await?;
        let request = to_request(json_body::<AcceptBody>(&body)?).map_err(api_error)?;
        state(cx)
            .legal
            .accept(user.id, request)
            .await
            .map_err(legal_api_error)
    }
    .await;
    match result {
        Ok(accepted) => no_store(cx, StatusCode::CREATED, AcceptedDto { accepted }),
        Err(error) => error.into_response(cx),
    }
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::post(
            "/api/v1/legal/acceptances",
            "legal",
            "The user accepted these versions",
        )
        .describe("Accepting a version twice is fine.")
        .auth(Auth::Bearer)
        .json_body::<AcceptBody>()
        .answers::<AcceptedDto>(201)
        .error(
            409,
            "`legal_version_not_current`: reload the status and show the new text",
        ),
    ]
}
