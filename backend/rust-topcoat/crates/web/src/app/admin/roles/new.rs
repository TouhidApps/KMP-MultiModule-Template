//! `GET /roles/new` and `POST /roles/new`: create a role.

use app_core::error::FieldErrors;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, view},
};

use super::{RoleValues, field_errors, index, role_form};
use crate::{
    auth::signed_in,
    http::{fragment, navigate},
    state::state,
    ui::page_header,
};

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let action = href!(submit).resolve(cx);
    let values = RoleValues::default();
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New role", subtitle: Some("Give it a clear name, such as “Support” or “Content editor”."))
        role_form(action: action.as_str(), values: &values, errors: &errors, submit_label: "Create role")
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = RoleValues::from_pairs(pairs);
    let actor = signed_in(cx).actor();
    match state(cx).roles.create(&actor, &values.to_input()).await {
        Ok(_) => navigate(cx, &href!(index).resolve(cx)),
        Err(error) => {
            let errors = field_errors(error)?;
            let action = href!(submit).resolve(cx);
            fragment(
                cx,
                view! { role_form(action: action.as_str(), values: &values, errors: &errors, submit_label: "Create role") },
            )
            .await
        }
    }
}
