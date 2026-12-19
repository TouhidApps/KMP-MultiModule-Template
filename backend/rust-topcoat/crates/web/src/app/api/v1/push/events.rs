//! `POST /api/v1/push/events`: the app reports pushes it received and the
//! ones the user tapped, in batches of at most 50.
//!
//! ```json
//! { "installationId": "…", "events": [
//!     { "pushId": "…", "event": "opened", "source": "tray", "occurredAt": "2026-11-02T10:16:03Z" } ] }
//! ```
//!
//! `event`: `received` (Android only) | `opened` | `list_opened`. An event
//! counts once per push and device, and only from a device the push was
//! sent to, so sending a batch again is harmless. Unknown event names are
//! skipped, so older servers accept newer apps. Answers
//! `{"data": {"counted": 1}}`.

use app_domain::push::{PushEvent, PushEventKind};
use chrono::{DateTime, Utc};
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

use super::super::auth::no_store;
use crate::openapi::Operation;
use crate::{
    http::{api_error, json_body},
    state::state,
};

#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "PushEventsRequest")]
#[serde(rename_all = "camelCase")]
struct EventsBody {
    installation_id: Uuid,
    events: Vec<EventBody>,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "PushEvent")]
#[serde(rename_all = "camelCase")]
struct EventBody {
    push_id: Uuid,
    event: String,
    occurred_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct CountedDto {
    counted: usize,
}

#[route(POST)]
pub async fn record(cx: &Cx, body: String) -> Result<Response> {
    let result = async {
        let body: EventsBody = json_body(&body)?;
        let push = &state(cx).push;
        let now = push.now();
        let events: Vec<PushEvent> = body
            .events
            .iter()
            .filter_map(|event| {
                Some(PushEvent {
                    push_id: event.push_id,
                    kind: PushEventKind::from_key(&event.event)?,
                    at: event.occurred_at.unwrap_or(now),
                })
            })
            .collect();
        if body.events.len() > events.len() {
            tracing::debug!(
                skipped = body.events.len() - events.len(),
                "push events with an unknown name"
            );
        }
        push.record_events(body.installation_id, &events)
            .await
            .map_err(api_error)
    }
    .await;
    match result {
        Ok(counted) => no_store(cx, StatusCode::OK, CountedDto { counted }),
        Err(error) => error.into_response(cx),
    }
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::post("/api/v1/push/events", "push", "Pushes received and opened")
            .describe("At most 50 events. `event`: `received` (Android only), `opened` or `list_opened`. Each counts once per push and device, so sending a batch again is harmless; unknown names are skipped.")
            .json_body::<EventsBody>()
            .answers::<CountedDto>(200),
    ]
}
