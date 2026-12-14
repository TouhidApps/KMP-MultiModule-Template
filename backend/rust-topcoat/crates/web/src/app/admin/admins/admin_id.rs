//! `POST /admins/{admin_id}/approve`, `./disable` and `./enable`.
//! Each returns the updated table row for htmx to swap in.

use app_domain::auth::Admin;
use topcoat::{
    Result,
    context::Cx,
    router::{module_param, response::Response, route},
    view::view,
};
use uuid::Uuid;

use super::rows::admin_row;
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
};

module_param!(pub admin_id: Uuid else not_found);

#[route(POST "./approve")]
pub async fn approve(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let admin = state(cx)
        .admins
        .approve(&actor, *admin_id(cx)?)
        .await
        .or_http()?;
    row(cx, &admin).await
}

#[route(POST "./disable")]
pub async fn disable(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let admin = state(cx)
        .admins
        .disable(&actor, *admin_id(cx)?)
        .await
        .or_http()?;
    row(cx, &admin).await
}

#[route(POST "./enable")]
pub async fn enable(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let admin = state(cx)
        .admins
        .enable(&actor, *admin_id(cx)?)
        .await
        .or_http()?;
    row(cx, &admin).await
}

async fn row(cx: &Cx, admin: &Admin) -> Result<Response> {
    fragment(cx, view! { admin_row(admin: admin) }).await
}
