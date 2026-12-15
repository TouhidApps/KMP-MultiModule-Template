//! `GET /pages/new` and `POST /pages/new`: create a page. Needs `pages.manage`.

use app_core::error::FieldErrors;
use app_domain::pages::permissions::MANAGE;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, view},
};

use super::{Notice, PageValues, form_outcome, page_form, page_id};
use crate::{
    auth::signed_in,
    http::{fragment, navigate},
    state::state,
    ui::page_header,
};

crate::auth::permission_layer!(MANAGE);

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let action = href!(submit).resolve(cx);
    let values = PageValues::default();
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New page", subtitle: Some("Saved as a draft until you tick Published."))
        page_form(action: action.as_str(), values: &values, errors: &errors, notice: Notice::None, submit_label: "Create page")
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = PageValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    match state(cx).pages.create(&actor, values.to_input()).await {
        Ok(created) => navigate(cx, &href!(page_id::edit, page_id: created.id).resolve(cx)),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(submit).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { page_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Create page") },
            ))
            .await
        }
    }
}
