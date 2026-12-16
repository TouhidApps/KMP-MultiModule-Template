//! `GET /emails/{email_key}`: one email's text, editable with
//! `emails.manage` (`POST ./save`, `./test`, `./reset`), read-only otherwise.
//! `POST ./preview` fills the form's text in with sample values.

use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::Localized,
};
use app_domain::emails::{
    EmailDef, EmailInput, EmailPreview, EmailTemplate, MAX_SUBJECT_CHARS, permissions::MANAGE,
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};

use super::{email_badges, index};
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{
        FormNotice, Tone, alert, checkbox_field, form_outcome, form_status, localized_field,
        page_header, submit_button,
    },
};

module_param!(pub email_key: String else not_found);

const CARD: &str = "rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";
const SECONDARY: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold text-slate-700 ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2";
const DANGER: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2";

fn from_template(template: &EmailTemplate) -> EmailInput {
    EmailInput {
        subject: template.subject.clone(),
        body: template.body.clone(),
        enabled: template.enabled,
        revision: template.revision,
    }
}

fn from_pairs(pairs: &[(String, String)]) -> EmailInput {
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    EmailInput {
        subject: Localized::from_form("subject", pairs).unwrap_or_default(),
        body: Localized::from_form("body", pairs).unwrap_or_default(),
        enabled: value("enabled") == Some("true"),
        revision: value("revision")
            .and_then(|revision| revision.parse().ok())
            .unwrap_or_default(),
    }
}

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let key = email_key(cx)?;
    let actor = signed_in(cx).actor();
    let template = state(cx).emails.get(&actor, key).await.or_http()?;
    let values = from_template(&template);
    let errors = FieldErrors::new();
    let can_manage = can(cx, MANAGE);
    let reset_url = href!(reset, email_key: key.clone()).resolve(cx);
    Ok(view! {
        page_header(title: template.def.label, subtitle: Some(template.def.description),
            <div class="flex flex-wrap items-center gap-2">
                <span class="text-sm text-slate-500">(template.def.audience.label())</span>
                email_badges(email: &template)
            </div>
        )
        email_form(def: template.def, values: &values, errors: &errors, notice: FormNotice::None)
        if can_manage && template.customised {
            <form method="post" action=(reset_url.as_str()) class="mt-6">
                <button type="submit" hx-post=(reset_url.as_str()) hx-confirm="Go back to the built-in text? Your text is lost." class=(DANGER)>"Use the built-in text"</button>
            </form>
        }
    })
}

/// The text, its values, a preview and the test button.
#[component]
async fn email_form(
    cx: &Cx,
    def: &'static EmailDef,
    values: &EmailInput,
    errors: &FieldErrors,
    notice: FormNotice,
) -> Result<impl View> {
    let app = state(cx);
    let actor = signed_in(cx).actor();
    let read_only = !can(cx, MANAGE);
    let action = href!(save, email_key: def.key.to_owned()).resolve(cx);
    let preview_url = href!(preview, email_key: def.key.to_owned()).resolve(cx);
    let test_url = href!(test, email_key: def.key.to_owned()).resolve(cx);
    let previews = app.emails.preview(&actor, def.key, values).or_http()?;
    let subject_hint = format!("One line, up to {MAX_SUBJECT_CHARS} characters.");
    let test_hint = format!(
        "A test sends this form to {} with sample values, without saving it.{}",
        actor.email,
        if app.env.is_prod() {
            ""
        } else {
            " Without SMTP_URL, the email is only written to the server log."
        }
    );
    Ok(view! {
        <form method="post" action=(action.as_str()) hx-post=(action.as_str()) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="space-y-6">
                <div class=(format!("grid gap-4 {CARD}"))>
                    localized_field(label: "Subject", name: "subject", locales: &app.site.locales, value: &values.subject, errors: errors, required: true, hint: Some(subject_hint.as_str()))
                    localized_field(label: "Text", name: "body", locales: &app.site.locales, value: &values.body, errors: errors, multiline: true, required: true, rows: Some(12), hint: Some("Plain text. A language you leave empty gets the default language."))
                    value_list(def: def)
                </div>
                <div class=(format!("flex flex-wrap items-center justify-between gap-3 {CARD}"))>
                    <div>
                        if def.optional {
                            checkbox_field(label: "Send this email", name: "enabled", checked: values.enabled)
                        } else {
                            <p class="text-sm text-slate-500">"Always sent: people need it to sign in or to protect their account."</p>
                        }
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to emails"</a>
                        submit_button(label: "Save", disabled: read_only)
                    </div>
                </div>
            </fieldset>
            <div class=(CARD)>
                <div class="flex flex-wrap items-center gap-3">
                    <h2 class="mr-auto text-sm font-semibold text-slate-700">"Preview"</h2>
                    if !read_only {
                        <button type="button" hx-post=(preview_url.as_str()) hx-include="closest form" hx-target="#email-preview" hx-swap="innerHTML" class=(SECONDARY)>"Update preview"</button>
                        <button type="button" hx-post=(test_url.as_str()) hx-include="closest form" hx-target="#email-test" hx-swap="innerHTML" class=(SECONDARY)>"Send me a test"</button>
                    }
                </div>
                if !read_only {
                    <p class="mt-2 text-xs text-slate-500">(test_hint.as_str())</p>
                }
                <div id="email-test" class="mt-3" aria-live="polite"></div>
                <div id="email-preview" class="mt-3" aria-live="polite">preview_cards(previews: &previews)</div>
            </div>
        </form>
    })
}

/// The `{{values}}` the text can show.
#[component]
async fn value_list(cx: &Cx, def: &'static EmailDef) -> Result<impl View> {
    Ok(view! {
        <div>
            <h2 class="text-sm font-medium text-slate-700">"Values you can use"</h2>
            <dl class="mt-2 grid gap-2 text-sm sm:grid-cols-2">
                #[key(value.name)]
                for value in def.all_values() {
                    <div>
                        <dt>
                            <code class="rounded bg-slate-100 px-1.5 py-0.5 text-xs">(format!("{{{{{}}}}}", value.name))</code>
                            if value.required {
                                <span class="ml-2 text-xs font-medium text-rose-700">"Must be in the text"</span>
                            }
                        </dt>
                        <dd class="mt-0.5 text-xs text-slate-500">(value.description)</dd>
                    </div>
                }
            </dl>
        </div>
    })
}

#[component]
async fn preview_cards(cx: &Cx, previews: &[EmailPreview]) -> Result<impl View> {
    Ok(view! {
        if previews.is_empty() {
            <p class="text-sm text-slate-500">"Write a subject and text to preview them."</p>
        }
        <div class="grid gap-6 lg:grid-cols-2">
            #[key(email.locale.as_str())]
            for email in previews {
                <section class="min-w-0">
                    <p class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">(email.language.as_str())</p>
                    <article lang=(email.locale.as_str()) class="overflow-hidden rounded-lg border border-slate-200">
                        <h3 class="border-b border-slate-200 bg-slate-50 px-4 py-3 text-sm font-semibold break-words">(email.subject.as_str())</h3>
                        <div class="px-4 py-3 text-sm break-words whitespace-pre-wrap">(email.body.as_str())</div>
                    </article>
                </section>
            }
        </div>
    })
}

fn require_manage(cx: &Cx) -> Result<()> {
    if can(cx, MANAGE) {
        Ok(())
    } else {
        Err(to_http(AppError::Forbidden))
    }
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    let key = email_key(cx)?;
    let input = from_pairs(&pairs);
    match state(cx).emails.save(&actor, key, &input).await {
        // The whole page: its badges and reset button change too.
        Ok(_) => navigate(cx, &href!(show, email_key: key.clone()).resolve(cx)),
        Err(error) => {
            let (errors, notice) = form_outcome(error)?;
            let def = app_domain::emails::find(key).ok_or_else(|| to_http(AppError::NotFound))?;
            Box::pin(fragment(
                cx,
                view! { email_form(def: def, values: &input, errors: &errors, notice: notice) },
            ))
            .await
        }
    }
}

#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let previews = state(cx)
        .emails
        .preview(&actor, email_key(cx)?, &from_pairs(&pairs))
        .or_http()?;
    Box::pin(fragment(cx, view! { preview_cards(previews: &previews) })).await
}

#[route(POST "./test")]
pub async fn test(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    let result = state(cx)
        .emails
        .send_test(&actor, email_key(cx)?, &from_pairs(&pairs))
        .await;
    let (message, tone) = test_outcome(result, &actor.email)?;
    Box::pin(fragment(
        cx,
        view! { alert(message: message.as_str(), tone: tone) },
    ))
    .await
}

/// What the test button says afterwards.
fn test_outcome(result: AppResult<usize>, to: &str) -> Result<(String, Tone)> {
    match result {
        Ok(1) => Ok((format!("Sent a test to {to}."), Tone::Success)),
        Ok(count) => Ok((
            format!("Sent {count} tests to {to}, one per language."),
            Tone::Success,
        )),
        Err(AppError::Validation(fields)) => {
            let problem = fields.into_values().flatten().next().unwrap_or_default();
            Ok((format!("Not sent. {problem}"), Tone::Danger))
        }
        Err(AppError::RateLimited) => Ok((
            "Not sent: too many tests. Try again in 15 minutes.".to_owned(),
            Tone::Danger,
        )),
        Err(error) => Err(to_http(error)),
    }
}

#[route(POST "./reset")]
pub async fn reset(cx: &Cx) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    let key = email_key(cx)?;
    state(cx).emails.reset(&actor, key).await.or_http()?;
    navigate(cx, &href!(show, email_key: key.clone()).resolve(cx))
}
