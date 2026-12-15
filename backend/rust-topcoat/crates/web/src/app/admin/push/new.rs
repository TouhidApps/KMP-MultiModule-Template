//! `GET /push/new?template=` and `POST /push/new`: write a push, empty or
//! filled from a [template](super::templates). It is saved as a draft; it
//! is sent from its page, after an optional test send. Needs `push.send`.

use app_core::error::FieldErrors;
use app_domain::push::{PushTemplate, permissions::SEND};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, query_params, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{PushValues, SECONDARY, push_form, push_id, sender_banner, templates};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment, navigate},
    state::state,
    ui::{FormNotice, form_outcome, page_header},
};

crate::auth::permission_layer!(SEND);

#[query_params(error = bad_request)]
#[derive(Serialize, Default)]
pub struct NewQuery {
    /// A template's id: the form starts with its message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let query = query_params::<NewQuery>(cx)?;
    let actor = signed_in(cx).actor();
    let app = state(cx);
    let chosen = match query
        .template
        .as_deref()
        .and_then(|id| Uuid::parse_str(id).ok())
    {
        Some(id) => Some(app.push_templates.get(&actor, id).await.or_http()?),
        None => None,
    };
    let values = chosen
        .as_ref()
        .map_or_else(PushValues::new_push, |template| PushValues {
            template: Some(template.id.to_string()),
            ..PushValues::from(&template.to_push_input())
        });
    let templates = app.push_templates.list(&actor, None).await.or_http()?;
    let action = href!(submit).resolve(cx);
    let errors = FieldErrors::new();
    Ok(view! {
        page_header(title: "New push", subtitle: Some("Saved as a draft. On the next page you can send a test to your test devices, then send it or schedule it."))
        sender_banner()
        template_picker(templates: &templates, chosen: chosen.as_ref())
        push_form(action: action.as_str(), values: &values, errors: &errors, notice: FormNotice::None, submit_label: "Save draft")
    })
}

/// "Start from a template": a plain GET form, so it works without scripts.
#[component]
async fn template_picker(
    cx: &Cx,
    templates: &[PushTemplate],
    chosen: Option<&PushTemplate>,
) -> Result<impl View> {
    let action = href!(page).resolve(cx);
    let chosen_id = chosen.map(|template| template.id);
    Ok(view! {
        <form method="get" action=(action.as_str()) class="mb-6 flex flex-wrap items-end gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            if templates.is_empty() {
                <p class="text-sm text-slate-600">
                    "No push templates yet. "
                    <a href=(href!(templates::index)) class="font-medium text-brand-600 hover:text-brand-700">"Write one"</a>
                    " to start pushes you send often from it."
                </p>
            } else {
                <div class="min-w-0 flex-1 sm:max-w-sm">
                    <label for="template-picker" class="mb-1 block text-sm font-medium text-slate-700">"Start from a template"</label>
                    <select id="template-picker" name="template" class="w-full rounded-lg border-0 py-2.5 pr-8 pl-3 text-base shadow-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600 sm:py-2 sm:text-sm">
                        <option value="" selected=(chosen_id.is_none())>"Empty push"</option>
                        for template in templates {
                            <option value=(template.id.to_string()) selected=(chosen_id == Some(template.id))>(template.name.as_str())</option>
                        }
                    </select>
                </div>
                <button type="submit" class=(SECONDARY)>"Fill the form"</button>
                <a href=(href!(templates::index)) class="py-2 text-sm font-medium text-brand-600 hover:text-brand-700">"Manage templates"</a>
                if chosen.is_some() {
                    <p class="w-full text-xs text-slate-500">"Changes here don't change the template. Choose the audience below."</p>
                }
            }
        </form>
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
        Ok(created) => {
            if let Some(id) = values
                .template
                .as_deref()
                .and_then(|id| Uuid::parse_str(id).ok())
            {
                state(cx).push_templates.mark_used(id).await.or_http()?;
            }
            navigate(cx, &href!(push_id::show, push_id: created.id).resolve(cx))
        }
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
