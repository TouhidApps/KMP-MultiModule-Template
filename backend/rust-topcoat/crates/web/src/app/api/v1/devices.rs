//! `POST /api/v1/devices`: the app checks in on start, after signing in or
//! out, and when its push token changes. Docs: `docs/features/devices.md`.

use app_core::error::AppError;
use app_domain::{app_status::Platform, devices::DeviceCheckIn};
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

use super::{auth::no_store, me::signed_in_user};
use crate::openapi::{Auth, Operation};
use crate::{
    http::{api_error, bearer_token, json_body},
    state::state,
};

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct CheckInBody {
    installation_id: Uuid,
    platform: String,
    app_version: String,
    build: u32,
    os_version: Option<String>,
    model: Option<String>,
    locale: Option<String>,
    push_token: Option<String>,
    /// `true` from UAT and debug builds: the device gets test sends.
    #[serde(default)]
    test_build: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct DeviceDto {
    id: String,
    signed_in: bool,
    push_enabled: bool,
    /// Gets test sends of pushes (a test build, or marked by an admin).
    test_device: bool,
}

/// `{installationId, platform, appVersion, build, osVersion?, model?,
/// locale?, pushToken?, testBuild?}`. With a valid `Authorization: Bearer` token the
/// device belongs to that user; without one it is signed out. An expired
/// token is a `401`, so the app refreshes and checks in again.
#[route(POST)]
pub async fn check_in(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: CheckInBody = json_body(&body)?;
        let user_id = match bearer_token(cx) {
            Some(_) => Some(signed_in_user(cx).await?.id),
            None => None,
        };
        let platform: Platform = body.platform.parse().map_err(api_error)?;
        state(cx)
            .devices
            .check_in(
                DeviceCheckIn {
                    installation_id: body.installation_id,
                    platform,
                    app_version: body.app_version,
                    build: body.build,
                    os_version: body.os_version,
                    model: body.model,
                    locale: body.locale,
                    push_token: body.push_token,
                    test_build: body.test_build,
                },
                user_id,
            )
            .await
            .map_err(|error| match error {
                // Two installs racing for one push token.
                AppError::Conflict(_) => api_error(AppError::Conflict(
                    "This push token was just registered by another install. Try again.".into(),
                )),
                other => api_error(other),
            })
    }
    .await;
    match result {
        Ok(device) => no_store(
            cx,
            StatusCode::OK,
            DeviceDto {
                id: device.id.to_string(),
                signed_in: device.user_id.is_some(),
                push_enabled: device.push_token.is_some(),
                test_device: device.is_test(),
            },
        ),
        Err(error) => error.into_response(cx),
    }
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::post("/api/v1/devices", "devices", "Device check-in")
            .describe("On start, after signing in or out, and when the push token changes. With a valid token the device belongs to that user; without one it is signed out.")
            .auth(Auth::OptionalBearer)
            .json_body::<CheckInBody>()
            .answers::<DeviceDto>(200),
    ]
}
