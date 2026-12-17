//! Response helpers shared by htmx-aware handlers.

use topcoat::{
    Result,
    context::Cx,
    htmx::{HxRedirect, hx_request},
    router::{
        error::see_other,
        response::{IntoResponse, Response},
    },
    view::{View, ViewExt},
};

/// Sends the browser to `url`: `HX-Redirect` for htmx requests (a full page
/// load instead of swapping a page into a fragment), `303 See Other` otherwise.
pub fn navigate(cx: &Cx, url: &str) -> Result<Response> {
    if hx_request(cx) {
        (HxRedirect(url.to_owned()), "").into_response(cx)
    } else {
        see_other(url).into_response(cx)
    }
}

/// Renders a view as text, to place it in another page.
pub async fn html(cx: &Cx, view: impl View) -> Result<String> {
    Ok(view.single().await?.render(cx))
}

/// Renders a view as an HTML fragment response (no layout).
pub async fn fragment(cx: &Cx, view: impl View) -> Result<Response> {
    view.single().await?.into_response(cx)
}
