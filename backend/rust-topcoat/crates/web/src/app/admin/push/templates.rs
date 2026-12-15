//! `GET /push/templates?q=`: push templates by name, with search. A template
//! is a named message (title and text in each language, image, what a tap
//! opens); "Use" opens a new push filled with it. Writing them needs
//! `push.send`, as pushes do.
//!
//! - `templates/new.rs`: write one.
//! - `templates/template_id.rs`: edit or delete one.
//!
//! Docs: `docs/features/push.md#templates`.

pub mod new;
pub mod template_id;

use app_core::error::{AppError, FieldErrors};
use app_domain::push::{
    MAX_TEMPLATE_NAME_CHARS, MAX_TEMPLATES, PushTemplate, TemplateInput, permissions::SEND,
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params},
    view::{View, component, view},
};

use super::{BUTTON, PushValues, SECONDARY, message_fields, tap_action_fields};
use crate::{
    auth::{can, signed_in},
    http::ResultExt,
    state::state,
    ui::{
        Column, FormNotice, PHONE_ONLY, SECONDARY_CELL, data_table, date_time, first_error,
        form_status, page_header, submit_button, text_field,
    },
};

const HEADERS: [Column; 3] = [
    Column::main("Template"),
    Column::secondary("When tapped"),
    Column::secondary("Used"),
];

#[query_params(error = bad_request)]
#[derive(Serialize, Default)]
pub struct TemplatesQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
}

/// The template form's values: a name and the message fields of a push.
#[derive(Debug, Clone, Default)]
pub struct TemplateValues {
    pub name: String,
    pub message: PushValues,
}

impl TemplateValues {
    #[must_use]
    pub fn new_template() -> Self {
        Self {
            name: String::new(),
            message: PushValues::new_push(),
        }
    }

    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        Self {
            name: pairs
                .iter()
                .find(|(key, _)| key == "name")
                .map(|(_, value)| value.clone())
                .unwrap_or_default(),
            message: PushValues::from_pairs(pairs),
        }
    }

    #[must_use]
    pub fn to_input(&self) -> TemplateInput {
        let message = &self.message;
        TemplateInput {
            name: self.name.clone(),
            title: message.title.clone(),
            body: message.body.clone(),
            image_url: message.image_url.clone(),
            action: message.action.clone(),
            screen: message.screen.clone(),
            param: message.param.clone(),
            url: message.url.clone(),
        }
    }
}

impl From<&PushTemplate> for TemplateValues {
    fn from(template: &PushTemplate) -> Self {
        let input = template.to_input();
        Self {
            name: input.name,
            message: PushValues {
                title: input.title,
                body: input.body,
                image_url: input.image_url,
                action: input.action,
                screen: input.screen,
                param: input.param,
                url: input.url,
                revision: template.revision,
                ..PushValues::default()
            },
        }
    }
}

/// "Used 3 times · last 2026-01-01 10:00 UTC", or "Not used yet".
fn usage(template: &PushTemplate) -> String {
    match (template.use_count, template.last_used_at) {
        (0, _) | (_, None) => "Not used yet".to_owned(),
        (1, Some(at)) => format!("Used once · {}", date_time(at)),
        (count, Some(at)) => format!("Used {count} times · last {}", date_time(at)),
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<TemplatesQuery>(cx)?;
    let search = query.q.clone().unwrap_or_default();
    let actor = signed_in(cx).actor();
    let templates = state(cx)
        .push_templates
        .list(&actor, Some(search.as_str()))
        .await
        .or_http()?;
    let can_send = can(cx, SEND);
    let locales = &state(cx).site.locales;
    let default = locales.default_locale().clone();
    let colspan = HEADERS.len().to_string();
    let subtitle = format!(
        "Messages to start a push from: the text in each language, the image and what a tap opens. Up to {MAX_TEMPLATES} are listed."
    );
    Ok(view! {
        page_header(title: "Push templates", subtitle: Some(subtitle.as_str()),
            <div class="flex flex-wrap gap-3">
                <a href=(href!(super::index)) class=(SECONDARY)>"All pushes"</a>
                if can_send {
                    <a href=(href!(new::page)) class=(BUTTON)>"New template"</a>
                }
            </div>
        )
        <form method="get" role="search" class="mb-4">
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Search by name or title"
                aria-label="Search templates"
                class="w-full rounded-lg border-0 px-3 py-2.5 text-base shadow-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600 sm:max-w-xs sm:py-2 sm:text-sm"
            >
        </form>
        data_table(columns: &HEADERS, body_id: "template-rows",
            if templates.is_empty() {
                <tr>
                    <td colspan=(colspan.as_str()) class="px-4 py-10 text-center text-sm text-slate-500">
                        if search.is_empty() {
                            "No templates yet. Write one, or save a push as a template from its page."
                        } else {
                            "No templates match your search."
                        }
                    </td>
                </tr>
            }
            #[key(template.id.as_u128())]
            for template in &templates {
                <tr class="hover:bg-slate-50">
                    <td class="px-4 py-3">
                        <a href=(href!(template_id::show, template_id: template.id)) class="font-medium text-brand-600 hover:text-brand-700">(template.name.as_str())</a>
                        <p class="text-sm text-slate-600">(template.title.get(&default, locales))</p>
                        <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>(template.action.summary()) " · " (usage(template))</p>
                        if can_send {
                            <a href=(href!(super::new::page).query(super::new::NewQuery { template: Some(template.id.to_string()) })) class="mt-1 inline-block text-xs font-medium text-brand-600 hover:text-brand-700">"Use for a new push"</a>
                        }
                    </td>
                    <td class=(format!("px-4 py-3 text-sm text-slate-600 {SECONDARY_CELL}"))>(template.action.summary())</td>
                    <td class=(format!("px-4 py-3 text-sm whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(usage(template))</td>
                </tr>
            }
        )
    })
}

/// The template form: a name, then the message and tap action of a push.
#[component]
pub async fn template_form(
    cx: &Cx,
    action: &str,
    values: &TemplateValues,
    errors: &FieldErrors,
    notice: FormNotice,
    submit_label: &str,
    #[default] read_only: bool,
) -> Result<impl View> {
    let name_hint = format!("Only admins see it. Up to {MAX_TEMPLATE_NAME_CHARS} characters.");
    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.message.revision.to_string())>
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="space-y-6">
                <div class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    text_field(label: "Name", name: "name", value: values.name.as_str(), error: first_error(errors, "name"), hint: Some(name_hint.as_str()), required: true)
                </div>
                message_fields(values: &values.message, errors: errors)
                tap_action_fields(values: &values.message, errors: errors)
                <div class="flex flex-wrap items-center justify-end gap-3">
                    <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to templates"</a>
                    submit_button(label: submit_label, disabled: read_only)
                </div>
            </fieldset>
        </form>
    })
}

/// A field error, or another problem, for a form that only has a name.
#[must_use]
pub fn name_error(error: &AppError) -> Option<String> {
    match error {
        AppError::Validation(fields) => fields.values().flatten().next().cloned(),
        AppError::Conflict(message) => Some(message.clone()),
        _ => None,
    }
}
