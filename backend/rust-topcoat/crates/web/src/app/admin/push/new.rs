//! `GET /push/new` and `POST /push/new`: write a push. It is saved as a
//! draft; it is sent from its page, after an optional test send. Needs
//! `push.send`.

use app_core::error::FieldErrors;
use app_domain::push::permissions::SEND;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, view},
};

use super::{PushValues, push_form, push_id, sender_banner};
use crate::{
    auth::signed_in,
    http::{fragment, navigate},
    state::state,
    ui::{FormNotice, form_outcome, page_header},
};

crate::auth::permission_layer!(SEND);

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let action = href!(submit).resolve(cx);
    let values = PushValues::new_push();
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New push", subtitle: Some("Saved as a draft. On the next page you can send a test to your own phone, then send it or schedule it."))
        sender_banner()
        push_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save draft")
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = PushValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = match values.to_input() {
        Ok(input) => state(cx).push.create(&actor, input).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(created) => navigate(cx, &href!(push_id::show, push_id: created.id).resolve(cx)),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(submit).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { push_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save draft") },
            ))
            .await
        }
    }
}
