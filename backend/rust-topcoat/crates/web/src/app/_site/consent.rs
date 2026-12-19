//! `POST /consent`: keeps a visitor's answer to the cookie banner
//! ([`crate::consent`]) and sends them back to the page they were on.
//!
//! - `choice`: `accept` or `reject`; anything else is `400`.
//! - `back`: a path on this site; anything else goes to `/`.
//! - Rejecting also deletes Google Analytics cookies set before.
//! - A form sent from another site (`Sec-Fetch-Site: cross-site`) is
//!   refused, so no one can accept for a visitor.

use app_domain::landing::settings::GOOGLE_ANALYTICS_ID;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue,
        content::Form,
        error::{bad_request, forbidden},
        header::SET_COOKIE,
        request::headers,
        response::{Response, response_headers},
        route,
    },
};

use crate::{
    consent::remember,
    http::{ResultExt, navigate},
    state::state,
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
    let accepted = match value("choice") {
        "accept" => true,
        "reject" => false,
        _ => return Err(bad_request("Choose accept or reject.").into()),
    };
    remember(cx, accepted);
    if !accepted {
        forget_analytics(cx).await?;
    }
    navigate(cx, safe_back(value("back")))
}

/// A path on this site, never another site (`//other`, `/\other`).
pub(crate) fn safe_back(back: &str) -> &str {
    let local = back.starts_with('/')
        && !back.starts_with("//")
        && !back.contains('\\')
        && !back.chars().any(char::is_control);
    if local { back } else { "/" }
}

/// Expires the cookies Google Analytics sets (`_ga`, `_ga_<id>`), for this
/// host and for the site's domain, where Google puts them.
async fn forget_analytics(cx: &Cx) -> Result<()> {
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let id = settings.text(&GOOGLE_ANALYTICS_ID);
    let mut names = vec!["_ga".to_owned()];
    if let Some(suffix) = id.trim().strip_prefix("G-") {
        names.push(format!("_ga_{suffix}"));
    }
    let host = state(cx)
        .site
        .base_url
        .split("://")
        .nth(1)
        .unwrap_or_default()
        .split(['/', ':'])
        .next()
        .unwrap_or_default()
        .to_owned();
    let mut domains = vec![None];
    if host.contains('.') {
        domains.push(Some(host.trim_start_matches("www.").to_owned()));
    }
    for name in &names {
        for domain in &domains {
            let domain = domain
                .as_ref()
                .map(|domain| format!("; Domain={domain}"))
                .unwrap_or_default();
            let cookie = format!("{name}=; Max-Age=0; Path=/{domain}");
            if let Ok(value) = HeaderValue::from_str(&cookie) {
                response_headers(cx).append(SET_COOKIE, value);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::safe_back;

    #[test]
    fn only_paths_on_this_site_are_followed() {
        assert_eq!(safe_back("/bn/faq"), "/bn/faq");
        for other in [
            "",
            "https://evil.example",
            "//evil.example",
            "/\\evil.example",
            "faq",
        ] {
            assert_eq!(safe_back(other), "/", "{other}");
        }
    }
}
