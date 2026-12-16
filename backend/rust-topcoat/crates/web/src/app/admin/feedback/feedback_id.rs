//! `GET /admin/feedback/{feedback_id}`: one message with its screenshot,
//! sender and phone.
//!
//! - `POST ./status` (`status`): moves it; swaps the status card.
//! - `POST ./notes` (`note`): adds a private note; swaps the notes.
//! - `POST ./delete`: deletes it with its notes and screenshot.
//!
//! Every action but viewing needs `feedback.manage`.

use app_core::error::AppError;
use app_domain::feedback::{
    Feedback, FeedbackNote, FeedbackStatus, MAX_NOTE_CHARS, permissions::MANAGE,
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{index, status_tone};
use crate::{
    app::admin::users::user_id,
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{badge, date_time, first_error, page_header, submit_button, textarea_field},
};

module_param!(pub feedback_id: Uuid else not_found);

const CARD: &str = "rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let details = state(cx)
        .feedback
        .details(&signed_in(cx).actor(), *feedback_id(cx)?)
        .await
        .or_http()?;
    let (feedback, notes) = (details.feedback, details.notes);
    let title = format!("{} feedback", feedback.category.label());
    let subtitle = format!(
        "{} · sent {}",
        feedback.source.label(),
        date_time(feedback.created_at)
    );
    let screenshot_url = details.screenshot_url;
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← All feedback"</a>
        )
        <div class="grid items-start gap-6 lg:grid-cols-3">
            <div class="min-w-0 space-y-6 lg:col-span-2">
                <section class=(CARD)>
                    <h2 class="sr-only">"Message"</h2>
                    <p class="text-sm leading-6 break-words whitespace-pre-wrap">(feedback.message.as_str())</p>
                </section>
                if let Some(url) = &screenshot_url {
                    <section class=(CARD)>
                        <h2 class="mb-3 text-sm font-semibold">"Screenshot"</h2>
                        <a href=(url.as_str()) target="_blank" rel="noopener" title="Open full size">
                            <img src=(url.as_str()) alt="Screenshot sent with the feedback" class="max-h-[32rem] max-w-full rounded-lg border border-slate-200">
                        </a>
                        <p class="mt-2 text-xs text-slate-500">"The link works for 15 minutes; reload the page for a new one."</p>
                    </section>
                }
                notes_card(id: feedback.id, notes: &notes, draft: "", error: None)
            </div>
            <div class="min-w-0 space-y-6">
                status_card(feedback: &feedback)
                sender_card(feedback: &feedback)
                if can_manage {
                    <section class=(CARD)>
                        <h2 class="text-sm font-semibold">"Delete"</h2>
                        <p class="mt-1 text-sm text-slate-600">"Deletes the message, its screenshot and the notes."</p>
                        <button
                            type="button"
                            hx-post=(href!(delete, feedback_id: feedback.id).resolve(cx))
                            hx-confirm="Delete this feedback, its screenshot and its notes? This can't be undone."
                            class="mt-3 w-full rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                        >
                            "Delete feedback"
                        </button>
                    </section>
                }
            </div>
        </div>
    })
}

/// The status and one button per other status.
#[component]
async fn status_card(cx: &Cx, feedback: &Feedback) -> Result<impl View> {
    let url = href!(set_status, feedback_id: feedback.id).resolve(cx);
    let can_manage = can(cx, MANAGE);
    let changed = match (feedback.status_changed_at, &feedback.status_changed_by) {
        (Some(at), Some(by)) => format!("Changed {} by {by}", date_time(at)),
        _ => "Not handled yet".to_owned(),
    };
    Ok(view! {
        <section id="feedback-status" class=(CARD)>
            <div class="flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold">"Status"</h2>
                badge(label: feedback.status.label(), tone: status_tone(feedback.status))
            </div>
            <p class="mt-2 text-xs break-words text-slate-500">(changed)</p>
            if can_manage {
                <form method="post" action=(url.as_str()) hx-post=(url.as_str()) hx-target="#feedback-status" hx-swap="outerHTML" class="mt-4 grid gap-2">
                    for status in FeedbackStatus::ALL {
                        if status != feedback.status {
                            <button type="submit" name="status" value=(status.as_str()) class="rounded-lg px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2">
                                "Move to " (status.label())
                            </button>
                        }
                    }
                </form>
            }
        </section>
    })
}

/// `mailto:` for an address a stranger typed: only letters, digits and a
/// few marks stay as they are, so it can't add recipients or a subject.
fn mailto(address: &str) -> String {
    use std::fmt::Write as _;

    let mut url = String::from("mailto:");
    for byte in address.bytes() {
        if byte.is_ascii_alphanumeric() || b"@.-_+".contains(&byte) {
            url.push(char::from(byte));
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

/// Who sent it and from what.
#[component]
async fn sender_card(cx: &Cx, feedback: &Feedback) -> Result<impl View> {
    let reply_url = feedback.answer_to().map(mailto);
    let device = feedback.device.summary();
    let account = match (feedback.user_id, &feedback.user_email) {
        (Some(id), Some(email)) => Some((id, email.as_str())),
        _ => None,
    };
    let can_see_users = can(cx, app_domain::users::permissions::VIEW);
    Ok(view! {
        <section class=(CARD)>
            <h2 class="text-sm font-semibold">"Sender"</h2>
            <dl class="mt-3 space-y-3 text-sm">
                <div>
                    <dt class="text-xs text-slate-500">"Account"</dt>
                    <dd class="break-all">
                        if let Some((id, email)) = account {
                            if can_see_users {
                                <a href=(href!(user_id::detail, user_id: id)) class="text-brand-600 hover:text-brand-700">(email)</a>
                            } else {
                                (email)
                            }
                        } else {
                            "Not signed in"
                        }
                    </dd>
                </div>
                if let Some(email) = &feedback.reply_email {
                    <div>
                        <dt class="text-xs text-slate-500">"Email given"</dt>
                        <dd class="break-all">(email.as_str())</dd>
                    </div>
                }
                if !device.is_empty() {
                    <div>
                        <dt class="text-xs text-slate-500">"Phone and app"</dt>
                        <dd class="break-words">(device)</dd>
                    </div>
                }
                if let Some(locale) = &feedback.device.locale {
                    <div>
                        <dt class="text-xs text-slate-500">"Language"</dt>
                        <dd>(locale.as_str())</dd>
                    </div>
                }
                if let Some(id) = feedback.installation_id {
                    <div>
                        <dt class="text-xs text-slate-500">"Installation"</dt>
                        <dd class="font-mono text-xs break-all">(id.to_string())</dd>
                    </div>
                }
            </dl>
            if let Some(url) = reply_url {
                <a href=(url) class="mt-4 block rounded-lg bg-brand-600 px-4 py-3 text-center text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2">"Reply by email"</a>
            } else {
                <p class="mt-4 text-xs text-slate-500">"No address to answer to."</p>
            }
        </section>
    })
}

/// The private notes and the form that adds one. `draft` is the text of a
/// note that was not saved.
#[component]
async fn notes_card(
    cx: &Cx,
    id: Uuid,
    notes: &[FeedbackNote],
    draft: &str,
    error: Option<&str>,
) -> Result<impl View> {
    let url = href!(add_note, feedback_id: id).resolve(cx);
    let can_manage = can(cx, MANAGE);
    let hint = format!("Up to {MAX_NOTE_CHARS} characters. Notes can't be edited later.");
    Ok(view! {
        <section id="feedback-notes" class=(CARD)>
            <h2 class="text-sm font-semibold">"Private notes"</h2>
            <p class="mt-1 text-xs text-slate-500">"Only admins see these. The sender never does."</p>
            if notes.is_empty() {
                <p class="mt-3 text-sm text-slate-500">"No notes yet."</p>
            } else {
                <ul class="mt-3 divide-y divide-slate-100">
                    #[key(note.id.as_u128())]
                    for note in notes {
                        <li class="py-3">
                            <p class="text-sm break-words whitespace-pre-wrap">(note.text.as_str())</p>
                            <p class="mt-1 text-xs break-all text-slate-500">(note.author.as_str()) " · " (date_time(note.created_at))</p>
                        </li>
                    }
                </ul>
            }
            if can_manage {
                <form method="post" action=(url.as_str()) hx-post=(url.as_str()) hx-target="#feedback-notes" hx-swap="outerHTML" class="mt-4 space-y-3">
                    textarea_field(label: "Add a note", name: "note", value: draft, error: error, hint: Some(hint.as_str()))
                    submit_button(label: "Add note")
                </form>
            }
        </section>
    })
}

fn require_manage(cx: &Cx) -> Result<()> {
    if can(cx, MANAGE) {
        Ok(())
    } else {
        Err(to_http(AppError::Forbidden))
    }
}

fn value<'a>(pairs: &'a [(String, String)], name: &str) -> &'a str {
    pairs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
        .unwrap_or_default()
}

#[route(POST "./status")]
pub async fn set_status(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    let id = *feedback_id(cx)?;
    let status: FeedbackStatus = value(&pairs, "status").parse().or_http()?;
    let service = &state(cx).feedback;
    service.set_status(&actor, id, status).await.or_http()?;
    let details = service.details(&actor, id).await.or_http()?;
    fragment(cx, view! { status_card(feedback: &details.feedback) }).await
}

#[route(POST "./notes")]
pub async fn add_note(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    let id = *feedback_id(cx)?;
    let text = value(&pairs, "note");
    let service = &state(cx).feedback;
    let errors = match service.add_note(&actor, id, text).await {
        Ok(()) => None,
        Err(AppError::Validation(fields)) => Some(fields),
        Err(error) => return Err(to_http(error)),
    };
    let details = service.details(&actor, id).await.or_http()?;
    let error = errors
        .as_ref()
        .and_then(|fields| first_error(fields, "note"));
    let draft = if error.is_some() { text } else { "" };
    fragment(
        cx,
        view! { notes_card(id: id, notes: &details.notes, draft: draft, error: error) },
    )
    .await
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    state(cx)
        .feedback
        .delete(&actor, *feedback_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}

#[cfg(test)]
mod tests {
    use super::mailto;

    #[test]
    fn a_reply_address_cannot_add_recipients() {
        assert_eq!(mailto("ada+app@example.com"), "mailto:ada+app@example.com");
        assert_eq!(
            mailto("ada?bcc=eve@example.com"),
            "mailto:ada%3Fbcc%3Deve@example.com"
        );
    }
}
