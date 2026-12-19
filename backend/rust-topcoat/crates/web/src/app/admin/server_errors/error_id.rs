//! `GET /admin/server-errors/{error_id}`: one error with its chart and newest
//! reports.
//!
//! - `POST ./status` (`status`): moves it; swaps the status card.
//! - `POST ./delete`: deletes it with its counts and reports.
//!
//! Every action but viewing needs `server_errors.manage`.

use app_core::error::AppError;
use app_domain::{
    server_errors::{MAX_SAMPLES, ServerErrorGroup, ServerErrorSample, permissions::MANAGE},
    shared::ErrorStatus,
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::index;
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{Tone, badge, date_time, day_chart, error_status_card, page_header},
};

module_param!(pub error_id: Uuid else not_found);

const CARD: &str = "rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";
/// Characters of the message in the page title; all of it is below.
const TITLE_CHARS: usize = 80;

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let details = state(cx)
        .server_errors
        .details(&signed_in(cx).actor(), *error_id(cx)?)
        .await
        .or_http()?;
    let (group, samples, days) = (details.group, details.samples, details.days);
    let title = group.title(TITLE_CHARS);
    let subtitle = format!(
        "{} in all · first seen {} · last seen {}",
        group.total,
        date_time(group.first_seen_at),
        date_time(group.last_seen_at)
    );
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: title.as_str(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← All server errors"</a>
        )
        <div class="grid items-start gap-6 lg:grid-cols-3">
            <div class="min-w-0 space-y-6 lg:col-span-2">
                <section class=(CARD)>
                    <div class="flex flex-wrap items-center gap-2">
                        <h2 class="text-sm font-semibold">"Latest message"</h2>
                        if group.panic {
                            badge(label: "Panic", tone: Tone::Danger)
                        }
                    </div>
                    <p class="mt-2 text-sm leading-6 break-words whitespace-pre-wrap">(group.message.as_str())</p>
                </section>
                day_chart(title: "Errors per day", days: &days)
                reports(samples: &samples, panic: group.panic)
            </div>
            <div class="min-w-0 space-y-6">
                status_card(group: &group)
                where_card(group: &group)
                if can_manage {
                    <section class=(CARD)>
                        <h2 class="text-sm font-semibold">"Delete"</h2>
                        <p class="mt-1 text-sm text-slate-600">"Deletes the error with its counts and reports. If it happens again, it comes back as a new one."</p>
                        <button
                            type="button"
                            hx-post=(href!(delete, error_id: group.id).resolve(cx))
                            hx-confirm="Delete this error with its counts and reports? This can't be undone."
                            class="mt-3 w-full rounded-lg px-4 py-3 text-sm font-semibold text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50 sm:py-2"
                        >
                            "Delete error"
                        </button>
                    </section>
                }
            </div>
        </div>
    })
}

#[component]
async fn where_card(cx: &Cx, group: &ServerErrorGroup) -> Result<impl View> {
    let rows = [
        (group.source.label(), group.place.as_deref()),
        ("Source code", Some(group.location.as_str())),
        ("Log line", group.event.as_deref()),
    ];
    Ok(view! {
        <section class=(CARD)>
            <h2 class="text-sm font-semibold">"Where"</h2>
            <dl class="mt-3 space-y-3 text-sm">
                for (name, value) in rows {
                    if let Some(value) = value {
                        <div>
                            <dt class="text-xs text-slate-500">(name)</dt>
                            <dd class="font-mono text-xs break-all">(value)</dd>
                        </div>
                    }
                }
            </dl>
        </section>
    })
}

/// The newest reports; the first one is open.
#[component]
async fn reports(cx: &Cx, samples: &[ServerErrorSample], panic: bool) -> Result<impl View> {
    Ok(view! {
        <section class=(CARD)>
            <h2 class="text-sm font-semibold">"Latest reports"</h2>
            <p class="mt-1 text-xs text-slate-500">"The newest " (MAX_SAMPLES.to_string()) " are kept. Find everything else the server logged for a request by its ID in the log output."</p>
            <div class="mt-3 divide-y divide-slate-100">
                #[key(sample.id.as_u128())]
                for (position, sample) in samples.iter().enumerate() {
                    <details open=(position == 0) class="py-1">
                        <summary class="cursor-pointer py-2 text-sm break-words">
                            <span class="font-medium">(date_time(sample.occurred_at))</span>
                            if let Some(id) = sample.request_id {
                                <span class="text-xs break-all text-slate-500">" · request " <span class="font-mono">(id.to_string())</span></span>
                            }
                        </summary>
                        <p class="text-sm break-words whitespace-pre-wrap">(sample.message.as_str())</p>
                        <p class="mt-1 mb-2 font-mono text-xs break-all text-slate-500">(sample.location.as_str())</p>
                        if let Some(context) = &sample.context {
                            <pre class="mb-2 overflow-auto rounded-lg bg-slate-50 p-3 text-xs leading-5 text-slate-700" tabindex="0" aria-label="Details">(context.as_str())</pre>
                        }
                        if let Some(backtrace) = &sample.backtrace {
                            <pre class="theme-fixed mb-2 max-h-96 overflow-auto rounded-lg bg-slate-900 p-3 text-xs leading-5 text-slate-100" tabindex="0" aria-label="Backtrace">(backtrace.as_str())</pre>
                        } else if panic {
                            <p class="mb-2 text-xs text-slate-500">"No backtrace. Start the server with RUST_BACKTRACE=1 to get one."</p>
                        }
                    </details>
                }
            </div>
        </section>
    })
}

#[component]
async fn status_card(cx: &Cx, group: &ServerErrorGroup) -> Result<impl View> {
    let url = href!(set_status, error_id: group.id).resolve(cx);
    Ok(view! {
        error_status_card(
            status: group.status,
            changed_at: group.status_changed_at,
            changed_by: group.status_changed_by.as_deref(),
            opened_again: "it happened again",
            url: url.as_str(),
            can_manage: can(cx, MANAGE),
            note: "A resolved error opens again when it happens again. An ignored one is only counted."
        )
    })
}

fn require_manage(cx: &Cx) -> Result<()> {
    if can(cx, MANAGE) {
        Ok(())
    } else {
        Err(to_http(AppError::Forbidden))
    }
}

#[route(POST "./status")]
pub async fn set_status(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    let id = *error_id(cx)?;
    let status: ErrorStatus = pairs
        .iter()
        .find(|(key, _)| key == "status")
        .map(|(_, value)| value.as_str())
        .unwrap_or_default()
        .parse()
        .or_http()?;
    let service = &state(cx).server_errors;
    service.set_status(&actor, id, status).await.or_http()?;
    let details = service.details(&actor, id).await.or_http()?;
    fragment(cx, view! { status_card(group: &details.group) }).await
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    state(cx)
        .server_errors
        .delete(&actor, *error_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}
