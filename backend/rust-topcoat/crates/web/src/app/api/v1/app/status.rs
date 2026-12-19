//! `GET /api/v1/app/status?platform=android&build=12`
//!
//! Public and cacheable for 30 seconds. Tells the app whether to show a
//! maintenance screen or a soft/force update dialog. The response matches the
//! KMP app's `AppStatusDto` (`feature/appStatus`).

use app_domain::app_status::{AppStatus, Platform};
use chrono::SecondsFormat;
use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue,
        header::CACHE_CONTROL,
        query_params,
        response::{IntoResponse, Response},
        route,
    },
};

use crate::openapi::Operation;
use crate::{
    http::{Envelope, api_error},
    state::state,
};

#[query_params(error = bad_request)]
pub struct StatusQuery {
    platform: String,
    build: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppStatusDto {
    update: UpdateDto,
    maintenance: Option<MaintenanceDto>,
    server_time: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDto {
    r#type: &'static str,
    latest_version: Option<String>,
    latest_build: Option<u32>,
    min_supported_build: Option<u32>,
    store_url: Option<String>,
    remind_after_hours: Option<u32>,
    title: Option<String>,
    message: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceDto {
    id: String,
    phase: &'static str,
    starts_at: Option<String>,
    ends_at: Option<String>,
    title: Option<String>,
    message: Option<String>,
}

fn iso(at: chrono::DateTime<chrono::Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl From<AppStatus> for AppStatusDto {
    fn from(status: AppStatus) -> Self {
        let policy = status.policy;
        Self {
            update: UpdateDto {
                r#type: status.update_type.as_str(),
                latest_version: policy.as_ref().map(|p| p.latest_version.clone()),
                latest_build: policy.as_ref().map(|p| p.latest_build),
                min_supported_build: policy.as_ref().map(|p| p.min_supported_build),
                store_url: policy.as_ref().map(|p| p.store_url.clone()),
                remind_after_hours: policy.as_ref().map(|p| p.remind_after_hours),
                title: None,
                message: policy.and_then(|p| p.message),
            },
            maintenance: status.maintenance.map(|maintenance| MaintenanceDto {
                // Stable per maintenance window, so the app can remember dismissals.
                id: maintenance.started_at.map_or_else(
                    || "maintenance".to_owned(),
                    |at| format!("maintenance-{}", at.timestamp()),
                ),
                phase: "active",
                starts_at: maintenance.started_at.map(iso),
                ends_at: None,
                title: None,
                message: maintenance.message,
            }),
            server_time: iso(status.server_time),
        }
    }
}

#[route(GET)]
pub async fn app_status(cx: &Cx) -> Result<Response> {
    let query = query_params::<StatusQuery>(cx)?;
    let result = async {
        let platform: Platform = query.platform.parse()?;
        state(cx).app_status.status_for(platform, query.build).await
    }
    .await;

    match result {
        Ok(status) => (
            [(
                CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=30"),
            )],
            Envelope::data(AppStatusDto::from(status)),
        )
            .into_response(cx),
        Err(error) => api_error(error).into_response(cx),
    }
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/v1/app/status", "app", "Maintenance and update status")
            .describe("Whether to show a maintenance screen or a soft/force update dialog. Public, cacheable for 30 seconds. `/api/v1/app/config` includes the same answer.")
            .required_query("platform", "string", "`android`, `ios`, `desktop` or `web`.")
            .required_query("build", "integer", "The app's build number.")
            .answers::<AppStatusDto>(200)
            .error(400, "`bad_request`: `platform` or `build` missing or wrong"),
    ]
}
