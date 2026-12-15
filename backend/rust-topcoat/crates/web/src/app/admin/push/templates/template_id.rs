//! `GET /push/templates/{template_id}`: a push template, editable with
//! `push.send` (`POST ./save`, `POST ./delete`), read-only otherwise.
//! Deleting one leaves the pushes started from it as they are.

use app_core::error::{AppError, FieldErrors};
use app_domain::push::permissions::SEND;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, view},
};
use uuid::Uuid;

use super::{TemplateValues, index, template_form, usage};
use crate::{
    app::admin::push::{BUTTON, new},
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{FormNotice, form_outcome, page_header},
};

module_param!(pub template_id: Uuid else not_found);

const DANGER: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2";

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let id = *template_id(cx)?;
    let actor = signed_in(cx).actor();
    let template = state(cx).push_templates.get(&actor, id).await.or_http()?;
    let values = TemplateValues::from(&template);
    let errors = FieldErrors::new();
    let can_send = can(cx, SEND);
    let action = href!(save, template_id: id).resolve(cx);
    let delete_url = href!(delete, template_id: id).resolve(cx);
    let use_url = href!(new::page)
        .query(new::NewQuery {
            template: Some(id.to_string()),
        })
        .resolve(cx);
    let subtitle = usage(&template);
    Ok(view! {
        page_header(title: template.name.as_str(), subtitle: Some(subtitle.as_str()),
            if can_send {
                <a href=(use_url.as_str()) class=(BUTTON)>"Use for a new push"</a>
            }
        )
        template_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save changes", read_only: !can_send)
        if can_send {
            <form method="post" action=(delete_url.as_str()) class="mt-6">
                <button type="submit" hx-post=(delete_url.as_str()) hx-confirm="Delete this template? Pushes started from it keep their text." class=(DANGER)>"Delete template"</button>
            </form>
        }
    })
}

fn require_send(cx: &Cx) -> Result<()> {
    if can(cx, SEND) {
        Ok(())
    } else {
        Err(to_http(AppError::Forbidden))
    }
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_send(cx)?;
    let id = *template_id(cx)?;
    let values = TemplateValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    match state(cx)
        .push_templates
        .update(&actor, id, values.message.revision, values.to_input())
        .await
    {
        Ok(_) => navigate(cx, &href!(show, template_id: id).resolve(cx)),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let action = href!(save, template_id: id).resolve(cx);
            Box::pin(fragment(
                cx,
                view! { template_form(action: action.as_str(), values: &values, errors: &errors, notice: notice, submit_label: "Save changes") },
            ))
            .await
        }
    }
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    require_send(cx)?;
    let actor = signed_in(cx).actor();
    state(cx)
        .push_templates
        .delete(&actor, *template_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}
