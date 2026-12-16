//! JSON API for the KMP app. Every response uses the `{data, error}` envelope.
//!
//! Every call first passes [`limit_calls`] (`docs/features/rate-limits.md`).

pub mod v1;

use app_core::error::AppError;
use app_domain::rate_limits::OverLimit;
use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, HeaderValue, Next,
        header::RETRY_AFTER,
        layer,
        request::client_ip,
        response::{IntoResponse, Response},
    },
};

use crate::{
    http::{api_error, bearer_token, installation_id, route_label},
    state::state,
};

/// Refuses callers with too many calls a minute: `429` in the usual envelope,
/// with the seconds to wait in `Retry-After`.
#[layer]
async fn limit_calls(cx: &Cx, body: Body, next: Next<'_>) -> Result<Response> {
    match check(cx).await {
        Ok(()) => next.run(cx, body).await,
        Err(limit) => {
            let mut response = api_error(AppError::RateLimited).into_response(cx)?;
            let seconds = HeaderValue::from(limit.retry_after_seconds);
            response.headers_mut().insert(RETRY_AFTER, seconds);
            Ok(response)
        }
    }
}

async fn check(cx: &Cx) -> std::result::Result<(), OverLimit> {
    let route = route_label(cx);
    let limits = &state(cx).rate_limits;
    // A broken install ID is answered by the routes that need it.
    let install = installation_id(cx).ok().flatten();
    limits.check(client_ip(cx), install, &route).await?;
    // Asks the database, so only after the limits that don't.
    if let Some(token) = bearer_token(cx)
        && let Ok(Some(user_id)) = state(cx).accounts.user_id_of(token).await
    {
        limits.check_user(user_id, &route).await?;
    }
    Ok(())
}
