//! `GET /notices/new` and `POST /notices/new`: create a notice. Needs
//! `notices.manage`.

use app_core::error::FieldErrors;
use app_domain::notices::permissions::MANAGE;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, view},
};

use super::{NoticeValues, notice_form, notice_id};
use crate::{
    auth::signed_in,
    http::{fragment, navigate},
    state::state,
    ui::{FormNotice, form_outcome, page_header},
};

crate::auth::permission_layer!(MANAGE);

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let action = href!(submit).resolve(cx);
    let values = NoticeValues::default();
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New notice", subtitle: Some("It shows in the app from its start time; untick Shown to keep it as a draft."))
        notice_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Create notice")
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = NoticeValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = match values.to_input() {
        Ok(input) => state(cx).notices.create(&actor, input).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(created) => navigate(
            cx,
            &href!(notice_id::edit, notice_id: created.id).resolve(cx),
        ),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(submit).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { notice_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Create notice") },
            ))
            .await
        }
    }
}
