//! `GET /health`: `200 {"ok": true}` when the database answers, `503` otherwise.
//! Used by Docker, load balancers and uptime monitors.

use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, route},
};

use crate::state::state;

#[derive(Debug, Serialize)]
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
