//! `POST /auth/logout`: ends the session and returns to the sign-in page.

use topcoat::{
    Result,
    context::Cx,
    router::{href, response::Response, route},
    session,
};

use crate::{
    app::auth::login,
    auth::{current_admin, session_key},
    http::{ResultExt, navigate},
    state::state,
};

#[route(POST)]
pub async fn sign_out(cx: &Cx) -> Result<Response> {
    let admin = current_admin(cx).await?;
    if let Some(hash) = session::stop(cx).await?
        && let Some(admin) = admin
    {
        state(cx)
            .auth
            .sign_out(&admin, &session_key(&hash))
            .await
            .or_http()?;
    }
    navigate(cx, &href!(login::page).resolve(cx))
}
