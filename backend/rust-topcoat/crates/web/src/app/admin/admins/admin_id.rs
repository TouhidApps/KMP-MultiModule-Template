//! `POST /admins/{admin_id}/approve`, `./disable`, `./enable` and `./role`.
//! Each returns the updated table row for htmx to swap in.

use app_domain::auth::Admin;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, module_param, response::Response, route},
    view::view,
};
use uuid::Uuid;

use serde::Deserialize;

use super::rows::{admin_row, grantable_roles};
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

#[derive(Debug, Deserialize)]
pub struct RoleForm {
    role_id: Uuid,
}

#[route(POST "./role")]
pub async fn change_role(cx: &Cx, Form(form): Form<RoleForm>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let admin = state(cx)
        .admins
        .change_role(&actor, *admin_id(cx)?, form.role_id)
        .await
        .or_http()?;
    row(cx, &admin).await
}

async fn row(cx: &Cx, admin: &Admin) -> Result<Response> {
    let roles = grantable_roles(cx).await?;
    fragment(cx, view! { admin_row(admin: admin, roles: &roles) }).await
}
