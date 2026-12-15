//! `GET /faqs`: every FAQ in order, hidden ones included.
//!
//! - `faqs/new.rs`: add one at the end.
//! - `faqs/faq_id.rs`: edit, hide, move up or down, delete.
//! - `faqs/import.rs`: many at once from CSV or pasted spreadsheet cells.
//! - `faqs/export.rs`: the list as CSV, in the import's format.
//! - `POST /faqs/preview`: the form's answers, rendered as on the site.

pub mod export;
pub mod faq_id;
pub mod import;
pub mod new;

use app_core::{
    error::{AppError, FieldErrors},
    locale::Localized,
};
use app_domain::faqs::{
    Faq, FaqInput, MAX_FAQS,
    permissions::{MANAGE, VIEW},
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};

use crate::{
    auth::can,
    http::{ResultExt, to_http},
    state::state,
    ui::{
        Column, PHONE_ONLY, SECONDARY_CELL, Tone, alert, badge, checkbox_field, data_table,
        empty_state, localized_field, page_header, submit_button,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "faqs",
    nav: &[crate::modules::NavEntry {
        label: "FAQs",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

const HEADERS: [Column; 4] = [
    Column::main("#"),
    Column::main("Question"),
    Column::secondary("Languages"),
    Column::main(""),
];

pub const BUTTON: &str = "rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2";
pub const SECONDARY: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2";
const ROW_BUTTON: &str = "inline-flex min-h-11 min-w-11 items-center justify-center rounded-lg px-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-40 sm:min-h-8 sm:min-w-8 sm:text-xs";

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let faqs = state(cx).faqs.list().await.or_http()?;
    let can_manage = can(cx, MANAGE);
    let subtitle = format!(
        "Shown on the landing page (the first six), at /faq and in the app, in this order. Up to {MAX_FAQS}."
    );

    Ok(view! {
        page_header(title: "FAQs", subtitle: Some(subtitle.as_str()),
            <div class="flex flex-wrap gap-2">
                <a href=(href!(export::export)) class=(SECONDARY)>"Export CSV"</a>
                if can_manage {
                    <a href=(href!(import::page)) class=(SECONDARY)>"Import"</a>
                    <a href=(href!(new::page)) class=(BUTTON)>"New FAQ"</a>
                }
            </div>
        )
        faq_rows(faqs: faqs)
    })
}

/// The list; `faq_id.rs` swaps it in after a move.
#[component]
pub async fn faq_rows(cx: &Cx, faqs: Vec<Faq>) -> Result<impl View> {
    let app = state(cx);
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let can_manage = can(cx, MANAGE);
    let last = faqs.len().saturating_sub(1);

    Ok(view! {
        <div id="faq-list">
            if faqs.is_empty() {
                empty_state(title: "No FAQs yet", message: "Add the questions people ask most, or import them from a spreadsheet.")
            } else {
                data_table(columns: &HEADERS, body_id: "faq-rows",
                    #[key(faq.id.as_u128())]
                    for (row, faq) in faqs.iter().enumerate() {
                        let question = faq.question.get(&default, locales).to_owned();
                        let languages = language_names(cx, &faq.languages());
                        <tr class="hover:bg-slate-50">
                            <td class="px-4 py-3 text-slate-500 tabular-nums">((row + 1).to_string())</td>
                            <td class="px-4 py-3">
                                <p class="flex flex-wrap items-center gap-2 font-medium">
                                    (question.as_str())
                                    if !faq.active {
                                        badge(label: "Hidden")
                                    }
                                </p>
                                <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>(languages.as_str())</p>
                            </td>
                            <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>(languages.as_str())</td>
                            <td class="px-4 py-3 text-right whitespace-nowrap">
                                if can_manage {
                                    <button
                                        type="button"
                                        hx-post=(href!(faq_id::move_up, faq_id: faq.id))
                                        hx-target="#faq-list"
                                        hx-swap="outerHTML"
                                        disabled=(row == 0)
                                        aria-label=(format!("Move up: {question}"))
                                        class=(format!("{ROW_BUTTON} mr-1"))
                                    >"↑"</button>
                                    <button
                                        type="button"
                                        hx-post=(href!(faq_id::move_down, faq_id: faq.id))
                                        hx-target="#faq-list"
                                        hx-swap="outerHTML"
                                        disabled=(row == last)
                                        aria-label=(format!("Move down: {question}"))
                                        class=(format!("{ROW_BUTTON} mr-2"))
                                    >"↓"</button>
                                }
                                <a href=(href!(faq_id::edit, faq_id: faq.id)) class=(ROW_BUTTON)>
                                    if can_manage { "Edit" } else { "View" }
                                </a>
                            </td>
                        </tr>
                    }
                )
            }
        </div>
    })
}

/// "English, বাংলা" in the order of `LOCALES`.
fn language_names(cx: &Cx, codes: &[String]) -> String {
    state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter(|locale| codes.iter().any(|code| code == locale.as_str()))
        .map(|locale| locale.native_name().to_owned())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The form values, kept as typed so a failed submit shows them again.
#[derive(Debug, Clone)]
pub struct FaqValues {
    pub question: Localized,
    pub answer: Localized,
    pub active: bool,
    /// The revision the admin started from (edit only).
    pub revision: u32,
}

impl Default for FaqValues {
    fn default() -> Self {
        Self {
            question: Localized::new(),
            answer: Localized::new(),
            active: true,
            revision: 0,
        }
    }
}

impl FaqValues {
    /// Reads the urlencoded pairs; translated fields come as `question[en]`.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        Self {
            question: Localized::from_form("question", pairs).unwrap_or_default(),
            answer: Localized::from_form("answer", pairs).unwrap_or_default(),
            active: value("active").as_deref() == Some("true"),
            revision: value("revision")
                .and_then(|raw| raw.parse().ok())
                .unwrap_or_default(),
        }
    }

    #[must_use]
    pub fn to_input(&self) -> FaqInput {
        FaqInput {
            question: self.question.clone(),
            answer: self.answer.clone(),
            active: self.active,
        }
    }
}

impl From<&Faq> for FaqValues {
    fn from(faq: &Faq) -> Self {
        Self {
            question: faq.question.clone(),
            answer: faq.answer.clone(),
            active: faq.active,
            revision: faq.revision,
        }
    }
}

/// What the form shows above its fields after a submit.
#[derive(Debug, Default)]
pub enum Notice {
    #[default]
    None,
    Saved,
    /// Not a field problem: someone else saved, or the FAQ limit.
    Problem(String),
}

/// Field errors stay in the form, a conflict becomes a notice, anything
/// else an HTTP error.
pub fn form_outcome(error: AppError) -> Result<(FieldErrors, Notice)> {
    match error {
        AppError::Validation(fields) => Ok((fields, Notice::None)),
        AppError::Conflict(message) => Ok((FieldErrors::new(), Notice::Problem(message))),
        other => Err(to_http(other)),
    }
}

const MARKDOWN_HINT: &str = "Markdown: - lists, **bold**, *italic*, [links](https://…), mailto: and /privacy links. Keep it short; link to a page for more.";

#[component]
pub async fn faq_form(
    cx: &Cx,
    action: &str,
    values: &FaqValues,
    errors: &FieldErrors,
    notice: Notice,
    submit_label: &str,
    #[default] read_only: bool,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let preview_url = href!(preview).resolve(cx);
    let has_errors = !errors.is_empty();

    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            match &notice {
                Notice::Saved => alert(message: "Saved.", tone: Tone::Success),
                Notice::Problem(message) => alert(message: message.as_str(), tone: Tone::Danger),
                Notice::None => {
                    if has_errors {
                        alert(message: "Check the fields marked in red; a red dot marks a language with a problem.", tone: Tone::Danger)
                    }
                }
            }
            <fieldset disabled=(read_only) class="space-y-6">
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    localized_field(label: "Question", name: "question", locales: locales, value: &values.question, errors: errors, required: true)
                    localized_field(label: "Answer", name: "answer", locales: locales, value: &values.answer, errors: errors, multiline: true, required: true, rows: Some(6), hint: Some(MARKDOWN_HINT))
                    <div class="flex flex-wrap items-center gap-3">
                        <button
                            type="button"
                            hx-post=(preview_url.as_str())
                            hx-include="closest form"
                            hx-target="#faq-preview"
                            hx-swap="innerHTML"
                            class=(SECONDARY)
                        >"Preview"</button>
                        <p class="text-xs text-slate-500">"Shows every language as the website will."</p>
                    </div>
                    <div id="faq-preview" aria-live="polite"></div>
                </div>
                <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <div>
                        checkbox_field(label: "Shown", name: "active", checked: values.active)
                        <p class="text-xs text-slate-500">"Untick to hide it from the website and the app without deleting it."</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to FAQs"</a>
                        submit_button(label: submit_label, disabled: read_only)
                    </div>
                </div>
            </fieldset>
        </form>
    })
}

/// `POST /faqs/preview`: the submitted answers, rendered per language.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    crate::app::admin::pages::markdown_preview(cx, &pairs, "question", "answer").await
}
