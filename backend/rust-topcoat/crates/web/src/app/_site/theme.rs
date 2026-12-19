//! `POST /theme`: keeps a visitor's System / Light / Dark choice
//! ([`crate::theme`]) and sends them back to the page they were on.
//!
//! - `theme`: `system`, `light` or `dark`; anything else is `400`.
//! - `back`: a path on this site; anything else goes to `/`.
//! - A form sent from another site (`Sec-Fetch-Site: cross-site`) is refused.

use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{bad_request, forbidden},
        request::headers,
        response::Response,
        route,
    },
};

use super::consent::safe_back;
use crate::{
    http::navigate,
    theme::{Theme, remember},
};

#[route(POST)]
pub async fn choose(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if headers(cx)
        .get("sec-fetch-site")
        .is_some_and(|value| value.as_bytes() == b"cross-site")
    {
        return Err(forbidden().into());
    }
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
            .unwrap_or_default()
    };
    let Some(theme) = Theme::parse(value("theme")) else {
        return Err(bad_request("Choose system, light or dark.").into());
    };
    remember(cx, theme);
    navigate(cx, safe_back(value("back")))
}
