//! `GET /health`: `200 {"ok": true}` when the database answers, `503` otherwise.
//! Used by Docker, load balancers and uptime monitors.

use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::openapi::Operation;
use crate::state::state;

#[derive(Debug, Serialize, JsonSchema)]
pub struct Health {
    ok: bool,
}

#[route(GET)]
pub async fn health(cx: &Cx) -> Result<(StatusCode, Json<Health>)> {
    let ok = state(cx).health.is_healthy().await;
    let status = if ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    Ok((status, Json(Health { ok })))
}

/// `/health` in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/health", "system", "Is the server up?")
            .describe("`200 {\"ok\": true}` when the database answers, `503 {\"ok\": false}` otherwise. Not in the envelope. For Docker, load balancers and uptime monitors.")
            .answers_raw::<Health>(200),
    ]
}
