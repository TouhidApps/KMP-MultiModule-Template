//! `GET /push/templates/new` and `POST`: write a push template. Needs
//! `push.send`.

use app_core::error::FieldErrors;
use app_domain::push::permissions::SEND;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, view},
};

use super::{TemplateValues, template_form, template_id};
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
    let values = TemplateValues::new_template();
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New push template", subtitle: Some("The audience and send time are chosen on each push."))
        template_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save template")
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = TemplateValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    match state(cx)
        .push_templates
        .create(&actor, values.to_input())
        .await
    {
        Ok(created) => navigate(
            cx,
            &href!(template_id::show, template_id: created.id).resolve(cx),
        ),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(submit).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { template_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save template") },
            ))
            .await
        }
    }
}
