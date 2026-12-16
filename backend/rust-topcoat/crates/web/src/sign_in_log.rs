//! Records tries to sign in, for [`app_domain::login_analytics`]. Called by
//! the sign-in routes once the answer is known.

use app_core::error::AppResult;
use app_domain::{
    login_analytics::{Audience, Method, NewAttempt, Outcome},
    users::account::IssuedTokens,
};
use topcoat::{
    context::Cx,
    router::{
        header::USER_AGENT,
        request::{client_ip, headers},
    },
};

use crate::state::state;

/// The client's address. `client_ip` reads `X-Forwarded-For` only from
/// proxies listed in `TRUSTED_PROXIES`.
pub(crate) fn address(cx: &Cx) -> Option<String> {
    client_ip(cx).map(|ip| ip.to_string())
}

pub(crate) fn user_agent(cx: &Cx) -> Option<&str> {
    headers(cx)
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok())
}

async fn record(cx: &Cx, audience: Audience, method: Method, outcome: Outcome, email: &str) {
    let attempt = NewAttempt {
        audience,
        method,
        outcome,
        email: Some(email),
        ip: address(cx),
        user_agent: user_agent(cx),
    };
    state(cx).login_analytics.record(attempt).await;
}

/// A step of an admin's sign-in.
pub(crate) async fn admin(cx: &Cx, method: Method, outcome: Outcome, email: &str) {
    record(cx, Audience::Admin, method, outcome, email).await;
}

/// The app asked for an emailed code.
pub(crate) async fn app_code_sent(cx: &Cx, email: &str, result: &AppResult<()>) {
    let outcome = result
        .as_ref()
        .map_or_else(Outcome::of_error, |()| Outcome::CodeSent);
    record(cx, Audience::App, Method::EmailCode, outcome, email).await;
}

/// The app tried to sign in. `email` is what it sent; with Google and Apple
/// the address is only known when it worked.
pub(crate) async fn app(cx: &Cx, method: Method, email: &str, result: &AppResult<IssuedTokens>) {
    let (outcome, email) = match result {
        Ok(tokens) if tokens.new_account => (Outcome::AccountCreated, tokens.user.email.as_str()),
        Ok(tokens) => (Outcome::SignedIn, tokens.user.email.as_str()),
        Err(error) => (Outcome::of_error(error), email),
    };
    record(cx, Audience::App, method, outcome, email).await;
}
