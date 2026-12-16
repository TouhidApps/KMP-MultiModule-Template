//! `GET /go/{store}`: counts a click on a store button, then sends the
//! visitor to that platform's store (`/go/android`, `/go/ios`).
//!
//! The address comes from the admin's App status page, never from the
//! request, so this can't be used to send people to another site. `404`
//! while the platform has no store address.

use app_domain::app_status::Platform;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue, StatusCode,
        error::not_found,
        header::{CACHE_CONTROL, LOCATION},
        module_param,
        response::{IntoResponse, Response},
        route,
    },
};

use crate::{app::_site::web_client, http::ResultExt, state::state};

module_param!(pub store: String else not_found);

#[route(GET)]
pub async fn go(cx: &Cx) -> Result<Response> {
    let platform: Platform = store(cx)?.parse().map_err(|_| not_found())?;
    let url = state(cx)
        .app_status
        .release_policies()
        .await
        .or_http()?
        .into_iter()
        .find(|policy| policy.platform == platform)
        .map(|policy| policy.store_url)
        .filter(|url| !url.is_empty())
        .ok_or_else(not_found)?;
    let location = HeaderValue::from_str(&url).map_err(|_| not_found())?;
    state(cx)
        .web_analytics
        .store_clicked(&web_client(cx), platform);
    (
        StatusCode::FOUND,
        // Kept by a browser, the next click would not reach us.
        [
            (LOCATION, location),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        "",
    )
        .into_response(cx)
}
