//! `GET /faqs/new` and `POST /faqs/new`: add a FAQ at the end of the list.
//! Needs `faqs.manage`.

use app_core::error::FieldErrors;
use app_domain::faqs::permissions::MANAGE;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, view},
};

use super::{FaqValues, Notice, faq_form, form_outcome, index};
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
    let values = FaqValues::default();
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New FAQ", subtitle: Some("Added at the end of the list; move it up from there."))
        faq_form(action: action.as_str(), values: &values, errors: &errors, notice: Notice::None, submit_label: "Add FAQ")
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = FaqValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    match state(cx).faqs.create(&actor, values.to_input()).await {
        Ok(_) => navigate(cx, &href!(index).resolve(cx)),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(submit).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { faq_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Add FAQ") },
            ))
            .await
        }
    }
}
