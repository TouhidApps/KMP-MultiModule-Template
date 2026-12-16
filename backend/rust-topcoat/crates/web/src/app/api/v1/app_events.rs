//! `POST /api/v1/app-events`: what happened in the app, up to 100 events in
//! one call, signed in or not.
//!
//! ```json
//! {"platform": "android", "appVersion": "1.2.0", "events": [
//!   {"name": "screen_view", "screen": "profile"},
//!   {"name": "ui_click", "screen": "profile", "element": "save_button"},
//!   {"name": "profile_saved"}]}
//! ```
//!
//! - Names are `snake_case`; events with other names are skipped. Other
//!   fields are ignored and never stored.
//! - `X-Installation-Id` counts the install as active.
//! - Answers `202` with `{"accepted": 3, "enabled": true}`. With
//!   `enabled: false` the app sends nothing more until its next start.
//!   `429` after 120 calls an hour from one install or 6,000 from one address.
//!
//! Docs: `docs/features/app-analytics.md`.

use app_domain::app_analytics::{EventInput, EventSender};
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
use crate::{
    http::{api_error, installation_id, json_body},
    state::state,
};

const MAX_BODY_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    platform: String,
    #[serde(default)]
    app_version: String,
    events: Vec<EventBody>,
}

#[derive(Deserialize)]
struct EventBody {
    name: String,
    screen: Option<String>,
    element: Option<String>,
}

#[derive(Debug, Serialize)]
struct RecordedDto {
    accepted: usize,
    enabled: bool,
}

#[route(POST, with(BodyLimit::max(MAX_BODY_BYTES)))]
pub async fn record(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: Body = json_body(&body)?;
        let sender = EventSender {
            installation_id: installation_id(cx)?,
            address: client_ip(cx).map(|ip| ip.to_string()),
        };
        let events: Vec<EventInput> = body
            .events
            .into_iter()
            .map(|event| EventInput {
                name: event.name,
                screen: event.screen,
                element: event.element,
            })
            .collect();
        state(cx)
            .app_analytics
            .record(&sender, &body.platform, &body.app_version, &events)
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
