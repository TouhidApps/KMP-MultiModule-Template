//! Who is signed in.
//!
//! Topcoat keeps the session token in a `__Host-` `HttpOnly` cookie and hands us
//! its SHA-256 hash. The admin layer resolves the admin once per request and
//! stores it in the context; pages read it with [`signed_in`].

use std::time::SystemTime;

use app_domain::{
    auth::{Admin, SessionKey},
    shared::Permission,
};
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::{Cx, context},
    router::error::forbidden,
    session::{self, TokenHash},
};

use crate::{http::ResultExt, state::state};

/// Starts a browser session for `admin` after any successful sign-in.
pub async fn start_session(cx: &Cx, admin: &Admin) -> Result<()> {
    let session = session::start(cx).await?;
    state(cx)
        .auth
        .open_session(
            admin,
            session_key(&session.token_hash),
            to_utc(session.expires_at),
        )
        .await
        .or_http()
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
