//! Cookie consent on the website (roadmap 6.5, `docs/features/landing-page.md#cookie-consent`).
//!
//! The site itself needs no consent: its visit counts use no cookie, and
//! its only cookies are the admin's sign-in ones. Visitors are asked only
//! when admins turn on something that does need it: today Google Analytics
//! (Settings → Landing page). Then:
//!
//! - **Ask** until the visitor chooses: a banner where "Reject" is as easy
//!   as "Accept", and nothing from Google is loaded.
//! - The choice is kept for [`MAX_AGE_DAYS`] in the `__Host-consent`
//!   cookie (`analytics` or `none`), which only the server reads.
//! - A browser that sends Global Privacy Control (`Sec-GPC: 1`) and has
//!   not chosen counts as "Reject", without a banner.
//! - `/cookies` shows the choice and changes it.

use app_domain::landing::settings::{GOOGLE_ANALYTICS_ID, is_google_analytics_id};
use topcoat::{
    Result,
    context::Cx,
    cookie::{Cookie, Cookies, time},
    router::request::headers,
};

use crate::{auth::hardened_cookies, http::ResultExt, state::state};

/// The cookie's name, without the `__Host-` its jar adds.
pub const COOKIE: &str = "consent";
/// How long a choice is kept; then the visitor is asked again.
pub const MAX_AGE_DAYS: i64 = 180;

const ACCEPTED: &str = "analytics";
const REJECTED: &str = "none";

/// What this visitor has said about non-essential cookies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    /// Nothing on the site needs it.
    NotNeeded,
    /// Not chosen yet: show the banner, load nothing.
    Ask,
    Accepted,
    Rejected,
}

impl Consent {
    /// For keys of pages kept in memory, one copy per answer.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::NotNeeded => "-",
            Self::Ask => "ask",
            Self::Accepted => "yes",
            Self::Rejected => "no",
        }
    }
}

/// This visitor's answer, and the Google Analytics ID to load when they
/// accepted.
pub async fn consent(cx: &Cx) -> Result<(Consent, Option<String>)> {
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let id = settings.text(&GOOGLE_ANALYTICS_ID).trim().to_owned();
    if !is_google_analytics_id(&id) {
        return Ok((Consent::NotNeeded, None));
    }
    let chosen = hardened_cookies(cx)
        .get(COOKIE)
        .map(|cookie| cookie.value().to_owned());
    let answer = match chosen.as_deref() {
        Some(ACCEPTED) => Consent::Accepted,
        Some(REJECTED) => Consent::Rejected,
        _ if global_privacy_control(cx) => Consent::Rejected,
        _ => Consent::Ask,
    };
    let load = (answer == Consent::Accepted).then_some(id);
    Ok((answer, load))
}

/// Whether the visitor answered themselves (not only through Global
/// Privacy Control).
#[must_use]
pub fn has_chosen(cx: &Cx) -> bool {
    hardened_cookies(cx).get(COOKIE).is_some()
}

fn global_privacy_control(cx: &Cx) -> bool {
    headers(cx)
        .get("sec-gpc")
        .is_some_and(|value| value.as_bytes() == b"1")
}

/// Keeps the visitor's choice.
pub fn remember(cx: &Cx, accepted: bool) {
    let value = if accepted { ACCEPTED } else { REJECTED };
    hardened_cookies(cx).add(
        Cookie::build((COOKIE, value))
            .max_age(time::Duration::days(MAX_AGE_DAYS))
            .build(),
    );
}
