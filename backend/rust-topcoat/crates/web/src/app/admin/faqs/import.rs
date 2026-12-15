//! `GET /faqs/import`: add or replace FAQs from a spreadsheet.
//!
//! 1. The admin pastes a CSV file's text, or cells copied from Excel or
//!    Google Sheets (header row included), and picks Add or Replace.
//! 2. `POST ./preview` checks every row and shows what would happen. Nothing
//!    changes yet.
//! 3. When every row is fine, `POST /faqs/import` imports them all at once.
//!    The text is checked again, so an import never half-happens.
//!
//! Needs `faqs.manage`. File upload comes with the media library (step 2.5).

use app_core::error::AppError;
use app_domain::faqs::{
    ImportMode, ImportPreview,
    import::{MAX_IMPORT_BYTES, columns},
    permissions::MANAGE,
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};

use super::{BUTTON, SECONDARY, export, index};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{Tone, alert, badge, page_header},
};

crate::auth::permission_layer!(MANAGE);

#[derive(Debug, Deserialize)]
pub struct ImportForm {
    #[serde(default)]
    csv: String,
    #[serde(default)]
    mode: String,
}

impl ImportForm {
    fn mode(&self) -> Result<ImportMode> {
        self.mode.parse().map_err(to_http)
    }
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let header = columns(&state(cx).site.locales).join(",");
    let example = format!("{header}\nIs the app free?,Yes. Download it from your store.,,,yes");
    let preview_url = href!(preview).resolve(cx);
    let limit = format!("Up to {} KB.", MAX_IMPORT_BYTES / 1000);

    Ok(view! {
        page_header(title: "Import FAQs", subtitle: Some("Check the rows first; nothing changes until you import."),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← FAQs"</a>
        )
        <form method="post" action=(href!(submit)) class="space-y-6">
            <section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4 text-sm text-slate-700 shadow-sm sm:p-6">
                <h2 class="text-base font-semibold text-slate-900">"Format"</h2>
                <p>"The first row names the columns, in any order:"</p>
                <pre class="overflow-x-auto rounded-lg bg-slate-50 p-3 font-mono text-xs">(header.as_str())</pre>
                <ul class="list-disc space-y-1 pl-5">
                    <li>"Only the default language's question and answer are required; leave other languages empty to fall back."</li>
                    <li>"Answers may use Markdown: - lists, **bold**, [links](https://…)."</li>
                    <li><code>"active"</code>" is yes or no; empty means yes."</li>
                </ul>
                <p>
                    "Easiest: "
                    <a href=(href!(export::export)) class="font-medium text-brand-700 hover:underline">"export the current FAQs"</a>
                    ", edit the file in a spreadsheet, and import it with Replace."
                </p>
            </section>
            <section class="space-y-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                <div>
                    <label for="faq-csv" class="mb-1 block text-sm font-medium text-slate-700">"Rows"</label>
                    <textarea
                        id="faq-csv"
                        name="csv"
                        rows="12"
                        required=""
                        spellcheck="false"
                        placeholder=(example.as_str())
                        class="block w-full rounded-lg border-slate-300 font-mono text-xs shadow-sm focus:border-brand-600 focus:ring-brand-600"
                    ></textarea>
                    <p class="mt-1 text-xs text-slate-500">"Paste a CSV file's text, or select the cells in Excel or Google Sheets (header row included), copy and paste them here. " (limit.as_str())</p>
                </div>
                <fieldset>
                    <legend class="mb-2 text-sm font-medium text-slate-700">"What to do"</legend>
                    <div class="space-y-2 text-sm">
                        <label class="flex min-h-11 items-center gap-3 sm:min-h-0">
                            <input type="radio" name="mode" value="add" checked="" class="size-5 border-slate-300 text-brand-600 sm:size-4">
                            "Add them after the current FAQs"
                        </label>
                        <label class="flex min-h-11 items-center gap-3 sm:min-h-0">
                            <input type="radio" name="mode" value="replace" class="size-5 border-slate-300 text-brand-600 sm:size-4">
                            "Replace all current FAQs with them"
                        </label>
                    </div>
                </fieldset>
                <button
                    type="button"
                    hx-post=(preview_url.as_str())
                    hx-include="closest form"
                    hx-target="#import-result"
                    hx-swap="innerHTML"
                    class=(BUTTON)
                >"Check rows"</button>
            </section>
            <div id="import-result" aria-live="polite"></div>
        </form>
    })
}

/// `POST /faqs/import/preview`: the check, with an Import button when ready.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(form): Form<ImportForm>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let checked = state(cx)
        .faqs
        .preview_import(&actor, &form.csv, form.mode()?)
        .await
        .or_http()?;
    Box::pin(fragment(cx, view! { import_result(checked: checked) })).await
}

/// `POST /faqs/import`: imports, then back to the list; if the rows no
/// longer pass (the list changed meanwhile), shows the check again.
#[route(POST)]
pub async fn submit(cx: &Cx, Form(form): Form<ImportForm>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let mode = form.mode()?;
    let faqs = &state(cx).faqs;
    match faqs.import(&actor, &form.csv, mode).await {
        Ok(_) => navigate(cx, &href!(index).resolve(cx)),
        Err(AppError::Validation(_)) => {
            let checked = faqs
                .preview_import(&actor, &form.csv, mode)
                .await
                .or_http()?;
            Box::pin(fragment(cx, view! { import_result(checked: checked) })).await
        }
        Err(other) => Err(to_http(other)),
    }
}

#[component]
async fn import_result(cx: &Cx, checked: ImportPreview) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let default = locales.default_locale().clone();
    let ready = checked.is_ready();
    let count = checked.rows.len();
    let summary = summary(&checked);
    let submit_url = href!(submit).resolve(cx);
    let confirm = (checked.mode == ImportMode::Replace).then(|| {
        format!(
            "Delete all {} current FAQs and import {count}? This cannot be undone.",
            checked.existing
        )
    });
    let rows: Vec<CheckedRow> = checked
        .rows
        .iter()
        .map(|row| {
            let languages = locales
                .all()
                .iter()
                .filter(|locale| row.input.answer.exact(locale.as_str()).is_some())
                .map(|locale| locale.native_name().to_owned())
                .collect::<Vec<_>>()
                .join(", ");
            (
                row.line.to_string(),
                row.input.question.get(&default, locales).to_owned(),
                languages,
                row.input.active,
                row.problems.clone(),
            )
        })
        .collect();

    Ok(view! {
        <section class="space-y-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            alert(message: summary.as_str(), tone: if ready { Tone::Success } else { Tone::Danger })
            for problem in &checked.problems {
                <p class="text-sm text-rose-700">(problem.as_str())</p>
            }
            if !rows.is_empty() {
                checked_rows(rows: rows)
            }
            if ready {
                <div class="flex flex-wrap gap-3">
                    if let Some(confirm) = &confirm {
                        <button type="button" hx-post=(submit_url.as_str()) hx-include="closest form" hx-target="#import-result" hx-swap="innerHTML" hx-confirm=(confirm.as_str()) class=(BUTTON)>(format!("Replace with {count} FAQs"))</button>
                    } else {
                        <button type="button" hx-post=(submit_url.as_str()) hx-include="closest form" hx-target="#import-result" hx-swap="innerHTML" class=(BUTTON)>(format!("Import {count} FAQs"))</button>
                    }
                    <a href=(href!(index)) class=(SECONDARY)>"Cancel"</a>
                </div>
            }
        </section>
    })
}

/// One line per row: what the check found.
type CheckedRow = (String, String, String, bool, Vec<String>);

/// The summary above the rows.
fn summary(checked: &ImportPreview) -> String {
    let count = checked.rows.len();
    if checked.is_ready() {
        match checked.mode {
            ImportMode::Add => format!(
                "{count} FAQs ready to add after the current {}.",
                checked.existing
            ),
            ImportMode::Replace => format!(
                "{count} FAQs ready. They replace all {} current FAQs.",
                checked.existing
            ),
        }
    } else if checked.problems.is_empty() {
        format!(
            "{} of {count} rows have problems. Fix them and check again; nothing was imported.",
            checked.rows_with_problems()
        )
    } else {
        "The rows can't be imported yet; nothing was imported.".to_owned()
    }
}

/// The rows: line, question, languages, shown, problems.
#[component]
async fn checked_rows(cx: &Cx, rows: Vec<CheckedRow>) -> Result<impl View> {
    Ok(view! {
        <div class="overflow-x-auto">
            <table class="min-w-full divide-y divide-slate-200 text-sm">
                <thead>
                    <tr class="text-left text-slate-600">
                        <th scope="col" class="py-2 pr-4 font-semibold">"Line"</th>
                        <th scope="col" class="py-2 pr-4 font-semibold">"Question"</th>
                        <th scope="col" class="py-2 pr-4 font-semibold">"Languages"</th>
                        <th scope="col" class="py-2 font-semibold">"Check"</th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-slate-100">
                    for (line, question, languages, active, problems) in &rows {
                        <tr class=(if problems.is_empty() { "" } else { "bg-rose-50/60" })>
                            <td class="py-2 pr-4 align-top text-slate-500 tabular-nums">(line.as_str())</td>
                            <td class="py-2 pr-4 align-top">
                                (question.as_str())
                                if !*active {
                                    " " badge(label: "Hidden")
                                }
                            </td>
                            <td class="py-2 pr-4 align-top text-slate-600">(languages.as_str())</td>
                            <td class="py-2 align-top">
                                if problems.is_empty() {
                                    <span class="text-emerald-700">"OK"</span>
                                } else {
                                    <ul class="space-y-1 text-rose-700">
                                        for problem in problems {
                                            <li>(problem.as_str())</li>
                                        }
                                    </ul>
                                }
                            </td>
                        </tr>
                    }
                </tbody>
            </table>
        </div>
    })
}
