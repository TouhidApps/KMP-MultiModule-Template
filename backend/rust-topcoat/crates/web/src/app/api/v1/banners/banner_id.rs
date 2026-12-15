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
