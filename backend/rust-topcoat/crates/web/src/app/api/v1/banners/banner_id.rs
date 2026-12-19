//! `POST /api/v1/banners/{banner_id}/clicks`: the app reports a tap on a
//! banner. No body, no sign-in; `204` when counted, `404` when the banner
//! is unknown or no longer live (an old screen), so the app can ignore it.
//!
//! Counts are totals, not unique users: the app should report one tap per
//! tap, and never retry in a loop.

use app_core::error::AppError;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode, module_param,
        response::{IntoResponse, Response},
        route,
    },
};
use uuid::Uuid;

use crate::openapi::Operation;
use crate::{http::api_error, state::state};

module_param!(pub banner_id: String else not_found);

#[route(POST "./clicks")]
pub async fn clicks(cx: &Cx) -> Result<Response> {
    let Ok(id) = banner_id(cx)?.parse::<Uuid>() else {
        return api_error(AppError::NotFound).into_response(cx);
    };
    match state(cx).banners.record_click(id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(cx),
        Err(error) => api_error(error).into_response(cx),
    }
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::post(
            "/api/v1/banners/{banner_id}/clicks",
            "content",
            "Count a tap on a banner",
        )
        .describe("No body, no sign-in. One call per tap; never retry in a loop.")
        .path_param("banner_id", "The banner's `id`.")
        .answers_empty(204)
        .error(
            404,
            "`not_found`: unknown or no longer live; the app can ignore it",
        ),
    ]
}
