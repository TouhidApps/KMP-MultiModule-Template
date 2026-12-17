//! Who is signed in.
//!
//! Topcoat keeps the session token in a `__Host-` `HttpOnly` cookie and hands us
//! its SHA-256 hash. The admin layer resolves the admin once per request and
//! stores it in the context; pages read it with [`signed_in`].

use std::time::SystemTime;

use app_domain::{
    auth::{Admin, SessionKey},
    login_analytics::{Method, Outcome},
    shared::Permission,
};
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::{Cx, context},
    cookie::{Cookie, Cookies, SameSite, time},
    router::{error::forbidden, href, response::Response},
    session::{self, TokenHash},
};

use crate::{
    app::{admin, auth::two_factor},
    http::{ResultExt, navigate},
    sign_in_log,
    state::state,
};

/// Holds the second-step token between the password and the code.
const SECOND_STEP_COOKIE: &str = "second_step";

/// After a correct password or email code: a session and the dashboard, or,
/// with two-step sign-in on, the code page first.
pub async fn finish_sign_in(cx: &Cx, admin: &Admin, method: Method) -> Result<Response> {
    let app = state(cx);
    if app.two_factor.is_required(admin).await.or_http()? {
        let token = app.two_factor.start_second_step(admin).await.or_http()?;
        let minutes = app_domain::auth::SECOND_STEP_MINUTES;
        hardened_cookies(cx).add(
            Cookie::build((SECOND_STEP_COOKIE, token))
                .max_age(time::Duration::minutes(minutes))
                .build(),
        );
        sign_in_log::admin(cx, method, Outcome::NeedsTwoStep, admin.email.as_str()).await;
        return navigate(cx, &href!(two_factor::page).resolve(cx));
    }
    start_session(cx, admin, method).await?;
    navigate(cx, &href!(admin::dashboard).resolve(cx))
}

/// The pending second-step token, if the browser has one.
#[must_use]
pub fn second_step_token(cx: &Cx) -> Option<String> {
    hardened_cookies(cx)
        .get(SECOND_STEP_COOKIE)
        .map(|cookie| cookie.value().to_owned())
}

pub fn clear_second_step(cx: &Cx) {
    hardened_cookies(cx).remove(Cookie::from(SECOND_STEP_COOKIE));
}

/// Like the session cookie: `__Host-`, `Secure`, `HttpOnly`, `SameSite=Lax`.
pub(crate) fn hardened_cookies(cx: &Cx) -> impl Cookies {
    topcoat::cookie::cookies(cx)
        .override_same_site(SameSite::Lax)
        .override_http_only(true)
        .override_secure(true)
        .override_path("/")
        .override_prefix_host()
}

/// Starts a browser session for `admin` after any successful sign-in.
pub async fn start_session(cx: &Cx, admin: &Admin, method: Method) -> Result<()> {
    let session = session::start(cx).await?;
    state(cx)
        .auth
        .open_session(
            admin,
            session_key(&session.token_hash),
            to_utc(session.expires_at),
        )
        .await
        .or_http()?;
    sign_in_log::admin(cx, method, Outcome::SignedIn, admin.email.as_str()).await;
    Ok(())
}

/// The admin of the current request, added by the `admin` layer.
#[derive(Debug, Clone)]
pub struct SignedIn(pub Admin);

/// The signed-in admin. Only valid inside the `admin` route group.
#[must_use]
pub fn signed_in(cx: &Cx) -> &Admin {
    &context::<SignedIn>(cx).0
}

/// Whether the signed-in admin's role grants `permission`.
#[must_use]
pub fn can(cx: &Cx, permission: Permission) -> bool {
    signed_in(cx).role.permissions.contains(permission)
}

/// `403 Forbidden` unless the signed-in admin holds `permission`. Each admin
/// section calls this from its own `#[layer]` with its `view` permission;
/// services check `manage` permissions again on every change.
pub fn require(cx: &Cx, permission: Permission) -> Result<()> {
    if can(cx, permission) {
        Ok(())
    } else {
        Err(forbidden().into())
    }
}

/// Looks up the admin for the request's session cookie, if any.
pub async fn current_admin(cx: &Cx) -> Result<Option<Admin>> {
    let Some(hash) = session::token_hash(cx).await? else {
        return Ok(None);
    };
    state(cx)
        .auth
        .admin_for_session(&session_key(&hash))
        .await
        .or_http()
}

#[must_use]
pub fn session_key(hash: &TokenHash) -> SessionKey {
    SessionKey(**hash)
}

#[must_use]
pub fn to_utc(time: SystemTime) -> DateTime<Utc> {
    DateTime::<Utc>::from(time)
}

/// Guards an admin section: every page and action in the module that calls
/// it (and the modules below) needs `$permission`.
///
/// ```ignore
/// crate::auth::permission_layer!(app_domain::users::permissions::VIEW);
/// ```
macro_rules! permission_layer {
    ($permission:path) => {
        #[::topcoat::router::layer]
        async fn require_permission(
            cx: &::topcoat::context::Cx,
            body: ::topcoat::router::Body,
            next: ::topcoat::router::Next<'_>,
        ) -> ::topcoat::Result<::topcoat::router::response::Response> {
            $crate::auth::require(cx, $permission)?;
            next.run(cx, body).await
        }
    };
}
pub(crate) use permission_layer;
