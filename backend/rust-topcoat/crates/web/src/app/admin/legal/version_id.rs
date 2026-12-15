//! `GET /legal/{version_id}`: a draft to edit and publish, or a published
//! version to read (every language, and who accepted it).
//!
//! - `POST ./save`: save the draft; stays on the page with "Saved.".
//! - `POST ./publish`: save and publish (needs `legal.publish`); back to
//!   the list. A published version never changes again.
//! - `POST ./delete`: delete the draft.

use app_core::{
    error::{AppError, FieldErrors},
    locale::Localized,
};
use app_domain::legal::{
    DraftInput, LegalVersion, PublishInput, SHORT_NOTICE_DAYS,
    permissions::{EDIT, PUBLISH},
};
use chrono::{NaiveDateTime, TimeZone, Utc};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{index, preview};
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{
        Tone, alert, badge, checkbox_field, date_time, first_error, localized_field, page_header,
        prose, submit_button, text_field,
    },
};

module_param!(pub version_id: Uuid else not_found);

/// The form as typed, so a failed submit shows it again.
#[derive(Debug, Clone, Default)]
pub struct DraftValues {
    title: Localized,
    body: Localized,
    change_summary: Localized,
    revision: u32,
    /// `datetime-local` text in UTC; empty means at once.
    effective_at: String,
    requires_acceptance: bool,
}

impl DraftValues {
    fn from_pairs(pairs: &[(String, String)]) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        Self {
            title: Localized::from_form("title", pairs).unwrap_or_default(),
            body: Localized::from_form("body", pairs).unwrap_or_default(),
            change_summary: Localized::from_form("change_summary", pairs).unwrap_or_default(),
            revision: value("revision").parse().unwrap_or_default(),
            effective_at: value("effective_at"),
            requires_acceptance: value("requires_acceptance") == "true",
        }
    }

    fn from_version(version: &LegalVersion) -> Self {
        Self {
            title: version.title.clone(),
            body: version.body.clone(),
            change_summary: version.change_summary.clone(),
            revision: version.revision,
            effective_at: String::new(),
            requires_acceptance: version.requires_acceptance,
        }
    }

    fn text(&self) -> DraftInput {
        DraftInput {
            title: self.title.clone(),
            body: self.body.clone(),
            change_summary: self.change_summary.clone(),
        }
    }

    fn publish_input(&self) -> std::result::Result<PublishInput, AppError> {
        let raw = self.effective_at.trim();
        let effective_at = if raw.is_empty() {
            None
        } else {
            let parsed = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M").map_err(|_| {
                AppError::field(
                    "effective_at",
                    "Enter a date and time, or leave it empty for now.",
                )
            })?;
            Some(Utc.from_utc_datetime(&parsed))
        };
        Ok(PublishInput {
            effective_at,
            requires_acceptance: self.requires_acceptance,
        })
    }
}

/// What the form shows above its fields.
#[derive(Debug, Default)]
pub enum Notice {
    #[default]
    None,
    Saved,
    Problem(String),
}

fn outcome(error: AppError) -> Result<(FieldErrors, Notice)> {
    match error {
        AppError::Validation(fields) => Ok((fields, Notice::None)),
        AppError::Conflict(message) => Ok((FieldErrors::new(), Notice::Problem(message))),
        other => Err(to_http(other)),
    }
}

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let version = state(cx).legal.get(*version_id(cx)?).await.or_http()?;
    let title = format!("{}, version {}", version.doc_type.label(), version.version);
    let subtitle = if version.is_published() {
        format!(
            "Published {}. In effect from {}.",
            version.published_at.map(date_time).unwrap_or_default(),
            version.effective_at.map(date_time).unwrap_or_default()
        )
    } else {
        format!("Draft, last saved {}.", date_time(version.updated_at))
    };
    let values = DraftValues::from_version(&version);
    let errors = FieldErrors::new();

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← Privacy and terms"</a>
        )
        if version.is_published() {
            published_view(version: version)
        } else {
            draft_form(version: version, values: values, errors: errors, notice: Notice::None)
        }
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let id = *version_id(cx)?;
    let mut values = DraftValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let legal = &state(cx).legal;
    let (errors, notice) = match legal
        .save_draft(&actor, id, values.revision, values.text())
        .await
    {
        Ok(saved) => {
            values = DraftValues {
                revision: saved.revision,
                ..values
            };
            (FieldErrors::new(), Notice::Saved)
        }
        Err(error) => outcome(error)?,
    };
    let version = legal.get(id).await.or_http()?;
    Box::pin(fragment(
        cx,
        view! { draft_form(version: version, values: values, errors: errors, notice: notice) },
    ))
    .await
}

#[route(POST "./publish")]
pub async fn publish(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let id = *version_id(cx)?;
    let values = DraftValues::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let legal = &state(cx).legal;
    let result = match values.publish_input() {
        Ok(input) => {
            legal
                .publish(&actor, id, values.revision, values.text(), input)
                .await
        }
        Err(error) => Err(error),
    };
    match result {
        Ok(_) => navigate(cx, &href!(index).resolve(cx)),
        Err(error) => {
            let (errors, notice) = outcome(error)?;
            let version = legal.get(id).await.or_http()?;
            Box::pin(fragment(
                cx,
                view! { draft_form(version: version, values: values, errors: errors, notice: notice) },
            ))
            .await
        }
    }
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    state(cx)
        .legal
        .delete_draft(&actor, *version_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

const MARKDOWN_HINT: &str = "Markdown: ## and ### headings, - lists, **bold**, *italic*, [links](https://…). Replace every {{PLACEHOLDER}} and [REVIEW: …] note before publishing.";

#[component]
async fn draft_form(
    cx: &Cx,
    version: LegalVersion,
    values: DraftValues,
    errors: FieldErrors,
    notice: Notice,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let can_edit = can(cx, EDIT);
    let can_publish = can(cx, PUBLISH);
    let save_url = href!(save, version_id: version.id).resolve(cx);
    let publish_url = href!(publish, version_id: version.id).resolve(cx);
    let delete_url = href!(delete, version_id: version.id).resolve(cx);
    let preview_url = href!(preview).resolve(cx);
    let first = version.version == 1;
    let has_errors = !errors.is_empty();
    let confirm = format!(
        "Publish version {} of the {}? It can never be changed afterwards.",
        version.version,
        version.doc_type.label().to_lowercase()
    );
    let notice_hint = format!(
        "When users must accept, give them notice first: 30 days is common, less than {SHORT_NOTICE_DAYS} is short. Empty: at once."
    );

    Ok(view! {
        <form method="post" action=(save_url.as_str()) hx-post=(save_url.as_str()) hx-swap="outerHTML" class="space-y-6">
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
            <fieldset disabled=(!can_edit) class="space-y-6">
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    localized_field(label: "Title", name: "title", locales: locales, value: &values.title, errors: &errors, required: true)
                    localized_field(label: "Text", name: "body", locales: locales, value: &values.body, errors: &errors, multiline: true, required: true, rows: Some(20), hint: Some(MARKDOWN_HINT))
                    if !first {
                        localized_field(label: "What changed", name: "change_summary", locales: locales, value: &values.change_summary, errors: &errors, multiline: true, rows: Some(2), hint: Some("One or two sentences. Users who must accept read it first, and the website shows it before the date."))
                    }
                    <div class="flex flex-wrap items-center gap-3">
                        <button type="button" hx-post=(preview_url.as_str()) hx-include="closest form" hx-target="#legal-preview" hx-swap="innerHTML" class="rounded-lg px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2">"Preview"</button>
                        submit_button(label: "Save draft")
                    </div>
                    <div id="legal-preview" aria-live="polite"></div>
                </div>
            </fieldset>

            if can_publish {
                <section class="space-y-4 rounded-xl border border-brand-200 bg-white p-4 shadow-sm sm:p-6">
                    <div>
                        <h2 class="text-lg font-semibold">"Publish"</h2>
                        <p class="text-sm text-slate-600">"Publishing saves the text above and makes it final. A typo fix later is a new version that does not ask users again."</p>
                    </div>
                    <div class="grid gap-4 sm:grid-cols-2">
                        text_field(label: "In effect from (UTC)", name: "effective_at", value: values.effective_at.as_str(), input_type: "datetime-local", error: first_error(&errors, "effective_at"), hint: Some(notice_hint.as_str()))
                        <div>
                            if first {
                                <input type="hidden" name="requires_acceptance" value="true">
                                <p class="text-sm font-medium text-slate-700">"Users must accept"</p>
                                <p class="mt-1 text-xs text-slate-500">"Always, for the first version."</p>
                            } else {
                                checkbox_field(label: "Users must accept this version", name: "requires_acceptance", checked: values.requires_acceptance)
                                <p class="mt-1 text-xs text-slate-500">"For changes that matter to users. The app asks every signed-in user before they go on."</p>
                            }
                        </div>
                    </div>
                    <button
                        type="button"
                        hx-post=(publish_url.as_str())
                        hx-include="closest form"
                        hx-target="closest form"
                        hx-swap="outerHTML"
                        hx-confirm=(confirm.as_str())
                        class="rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2"
                    >(format!("Publish version {}", version.version))</button>
                </section>
            }

            if can_edit {
                <section class="rounded-xl border border-rose-200 bg-white p-4 sm:p-6">
                    <h2 class="text-sm font-semibold text-rose-800">"Delete draft"</h2>
                    <p class="mt-1 text-sm text-slate-600">"Published versions are not affected."</p>
                    <button
                        type="button"
                        hx-post=(delete_url.as_str())
                        hx-confirm="Delete this draft? This cannot be undone."
                        class="mt-4 rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                    >"Delete draft"</button>
                </section>
            }
        </form>
    })
}

/// A published version: details, acceptances and the text in every language.
#[component]
async fn published_view(cx: &Cx, version: LegalVersion) -> Result<impl View> {
    let app = state(cx);
    let counts: Vec<(String, u64)> = app
        .legal
        .acceptance_counts(version.doc_type)
        .await
        .or_http()?
        .into_iter()
        .filter(|count| count.version_id == version.id)
        .map(|count| (count.source.label().to_owned(), count.count))
        .collect();
    let languages: Vec<(String, String, String, String)> = app
        .site
        .locales
        .all()
        .iter()
        .filter_map(|locale| {
            let body = version.body.exact(locale.as_str())?;
            Some((
                locale.native_name().to_owned(),
                version
                    .title
                    .exact(locale.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                version
                    .change_summary
                    .exact(locale.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                body.to_owned(),
            ))
        })
        .collect();
    let consent = if version.requires_acceptance {
        "Users must accept"
    } else {
        "Not asked again"
    };

    Ok(view! {
        <div class="space-y-6">
            <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:grid-cols-3 sm:p-6">
                <div>
                    <p class="text-xs text-slate-500">"Consent"</p>
                    <p class="mt-1">badge(label: consent, tone: if version.requires_acceptance { Tone::Warning } else { Tone::Neutral })</p>
                </div>
                <div class="sm:col-span-2">
                    <p class="text-xs text-slate-500">"Accepted by"</p>
                    if counts.is_empty() {
                        <p class="mt-1 text-sm">"Nobody yet"</p>
                    } else {
                        <ul class="mt-1 space-y-1 text-sm">
                            for (source, count) in &counts {
                                <li>(format!("{source}: {count}"))</li>
                            }
                        </ul>
                    }
                </div>
            </div>
            for (language, title, summary, body) in &languages {
                <section class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <p class="text-xs font-semibold tracking-wide text-slate-500 uppercase">(language.as_str())</p>
                    <h2 class="mt-2 text-2xl font-semibold tracking-tight">(title.as_str())</h2>
                    if !summary.is_empty() {
                        <p class="mt-2 text-sm text-slate-600"><span class="font-medium">"What changed: "</span>(summary.as_str())</p>
                    }
                    <div class="mt-6">prose(source: body.as_str())</div>
                </section>
            }
        </div>
    })
}
