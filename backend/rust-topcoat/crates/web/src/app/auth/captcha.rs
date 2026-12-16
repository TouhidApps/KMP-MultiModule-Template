//! `GET /auth/captcha`: another sum for a form that is open, as an htmx
//! fragment. Forms get their first one with the page ([`captcha_field`]).

use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue,
        header::CACHE_CONTROL,
        response::{Response, response_headers},
        route,
    },
    view::view,
};

use crate::{http::fragment, ui::captcha_field};

#[route(GET)]
pub async fn fresh(cx: &Cx) -> Result<Response> {
    response_headers(cx).append(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    fragment(cx, view! { captcha_field() }).await
}
