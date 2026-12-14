//! `GET /api/v1/app/config?platform=android&build=12&installation_id=<uuid>`
//!
//! Everything the app needs on start, in one call: public settings, its
//! answer for every feature switch, and the app status (maintenance and
//! soft/force update). Public: the app calls it before sign-in.
//!
//! - `installation_id` is optional; without it, switches with a partial
//!   rollout are off.
//! - The response has an `ETag`. Send it back in `If-None-Match` and the
//!   server answers `304 Not Modified` with no body when nothing changed.
//! - `Cache-Control: private, max-age=30`: switches can differ per install,
//!   so shared caches must not keep it.
//!
//! Docs: `docs/features/remote-config.md`.

use std::collections::BTreeMap;

use app_core::error::{AppError, AppResult};
use app_domain::{
    app_status::Platform, features::ClientInfo, settings::SettingValue, shared::sha256,
};
use chrono::SecondsFormat;
use serde::Serialize;
use serde_json::Value;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue, StatusCode,
        header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH},
        query_params,
        request::headers,
        response::{IntoResponse, Response},
        route,
    },
};
use uuid::Uuid;

use super::status::AppStatusDto;
use crate::{
    http::{Envelope, api_error},
    state::state,
};

#[query_params(error = bad_request)]
pub struct ConfigQuery {
    platform: String,
    build: u32,
    installation_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfigDto {
    /// Public settings by key: `true`/`false`, a number, text, or for a
    /// translated setting an object of language → text.
    settings: BTreeMap<&'static str, Value>,
    /// Every switch's answer for this install, by key.
    features: BTreeMap<&'static str, bool>,
    /// The same as `GET /api/v1/app/status`, without its `serverTime`.
    status: Value,
    server_time: String,
}

fn setting_json(value: &SettingValue) -> Value {
    match value {
        SettingValue::Bool(on) => Value::Bool(*on),
        SettingValue::Int(number) => Value::from(*number),
        SettingValue::Text(text) => Value::String(text.clone()),
        SettingValue::Localized(texts) => serde_json::to_value(texts).unwrap_or(Value::Null),
    }
}

fn client_info(query: &ConfigQuery) -> AppResult<ClientInfo> {
    let installation_id = query
        .installation_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .map(|id| {
            Uuid::parse_str(id)
                .map_err(|_| AppError::field("installation_id", "Send the install's UUID."))
        })
        .transpose()?;
    Ok(ClientInfo {
        platform: query.platform.parse::<Platform>()?,
        build: query.build,
        installation_id,
    })
}

async fn build_config(cx: &Cx, client: ClientInfo) -> AppResult<(AppConfigDto, String)> {
    let app = state(cx);
    let settings = app.settings.snapshot().await?;
    let switches = app.features.snapshot().await?;
    let status = app
        .app_status
        .status_for(client.platform, client.build)
        .await?;
    let server_time = status
        .server_time
        .to_rfc3339_opts(SecondsFormat::Secs, true);

    let mut status =
        serde_json::to_value(AppStatusDto::from(status)).map_err(AppError::internal)?;
    if let Some(fields) = status.as_object_mut() {
        fields.remove("serverTime");
    }
    let config = AppConfigDto {
        settings: settings
            .public(app.settings.catalog())
            .map(|(key, value)| (key, setting_json(value)))
            .collect(),
        features: switches.for_client(&client).into_iter().collect(),
        status,
        server_time,
    };
    // Everything but the time, so the tag only changes with the content.
    let content = serde_json::to_string(&(&config.settings, &config.features, &config.status))
        .map_err(AppError::internal)?;
    let digest = sha256(&[&content]);
    let etag = format!("\"{}\"", hex(&digest[..12]));
    Ok((config, etag))
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// `true` when `If-None-Match` lists `etag` (or is `*`).
fn not_modified(cx: &Cx, etag: &str) -> bool {
    headers(cx)
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|tag| tag.trim().trim_start_matches("W/"))
        .any(|tag| tag == etag || tag == "*")
}

#[route(GET)]
pub async fn app_config(cx: &Cx) -> Result<Response> {
    let query = query_params::<ConfigQuery>(cx)?;
    let result = match client_info(query) {
        Ok(client) => build_config(cx, client).await,
        Err(error) => Err(error),
    };
    let (config, etag) = match result {
        Ok(built) => built,
        Err(error) => return api_error(error).into_response(cx),
    };
    let tag = HeaderValue::from_str(&etag).expect("hex is a valid header");
    let cache = HeaderValue::from_static("private, max-age=30");
    if not_modified(cx, &etag) {
        return (
            StatusCode::NOT_MODIFIED,
            [(ETAG, tag), (CACHE_CONTROL, cache)],
        )
            .into_response(cx);
    }
    (
        [(ETAG, tag), (CACHE_CONTROL, cache)],
        Envelope::data(config),
    )
        .into_response(cx)
}
