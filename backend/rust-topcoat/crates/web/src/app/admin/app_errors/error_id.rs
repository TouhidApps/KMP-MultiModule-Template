//! `GET /admin/app-errors/{error_id}`: one error with its chart, platforms,
//! versions and newest reports.
//!
//! - `POST ./status` (`status`): moves it; swaps the status card.
//! - `POST ./delete`: deletes it with its counts and reports.
//!
//! Every action but viewing needs `app_errors.manage`.

use app_core::error::AppError;
use app_domain::{
    app_errors::{
        CHART_DAYS, ErrorGroup, ErrorSample, ErrorStatus, MAX_SAMPLES, permissions::MANAGE,
    },
    app_status::Platform,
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
    ui::{Tone, badge, bar_percent, date_time, day_chart, error_status_card, page_header},
};

module_param!(pub error_id: Uuid else not_found);

const CARD: &str = "rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";
/// Versions listed; an error rarely needs the long tail.
const MAX_VERSIONS: usize = 8;

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let details = state(cx)
        .app_errors
        .details(&signed_in(cx).actor(), *error_id(cx)?)
        .await
        .or_http()?;
    let (group, samples, days) = (details.group, details.samples, details.days);
    let platforms: Vec<(String, u64)> = details
        .platforms
        .into_iter()
        .map(|(platform, count)| (platform.label().to_owned(), count))
        .collect();
    let versions: Vec<(String, u64)> = details
        .versions
        .into_iter()
        .take(MAX_VERSIONS)
        .map(|(platform, version, count)| (format!("{} {version}", platform.label()), count))
        .collect();
    let subtitle = format!(
        "{} in all · first seen {} · last seen {}",
        group.total,
        date_time(group.first_seen_at),
        date_time(group.last_seen_at)
    );
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: group.title(), subtitle: Some(subtitle.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← All app errors"</a>
        )
        <div class="grid items-start gap-6 lg:grid-cols-3">
            <div class="min-w-0 space-y-6 lg:col-span-2">
                <section class=(CARD)>
                    <div class="flex flex-wrap items-center gap-2">
                        <h2 class="text-sm font-semibold">"Latest message"</h2>
                        if group.fatal {
                            badge(label: "Crash", tone: Tone::Danger)
                        }
                    </div>
                    <p class="mt-2 text-sm leading-6 break-words whitespace-pre-wrap">(group.message.as_str())</p>
                </section>
                day_chart(title: "Errors per day", days: &days)
                reports(samples: &samples)
            </div>
            <div class="min-w-0 space-y-6">
                status_card(group: &group)
                shares(title: "Platforms", rows: &platforms)
                shares(title: "App versions", rows: &versions)
                <section class=(CARD)>
                    <h2 class="text-sm font-semibold">"Where"</h2>
                    <dl class="mt-3 space-y-3 text-sm">
                        <div>
                            <dt class="text-xs text-slate-500">"Exception"</dt>
                            <dd class="font-mono text-xs break-all">(group.exception_class.as_deref().unwrap_or("None"))</dd>
                        </div>
                        <div>
                            <dt class="text-xs text-slate-500">"Log tag"</dt>
                            <dd class="font-mono text-xs break-all">(group.tag.as_deref().unwrap_or("None"))</dd>
                        </div>
                    </dl>
                </section>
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

/// Names with their counts and a bar each, for the days of the chart.
#[component]
async fn shares(cx: &Cx, title: &str, rows: &[(String, u64)]) -> Result<impl View> {
    let most = rows.first().map_or(0, |(_, count)| *count);
    Ok(view! {
        <section class=(CARD)>
            <h2 class="text-sm font-semibold">(title)</h2>
            <p class="mt-1 text-xs text-slate-500">"Last " (CHART_DAYS.to_string()) " days"</p>
            if rows.is_empty() {
                <p class="mt-3 text-sm text-slate-500">"None in these days."</p>
            }
            <ul class="mt-3 space-y-3">
                for (name, count) in rows {
                    <li>
                        <div class="flex justify-between gap-2 text-sm">
                            <span class="break-all">(name.as_str())</span>
                            <span class="tabular-nums text-slate-600">(count.to_string())</span>
                        </div>
                        <div class="mt-1 h-1.5 rounded-full bg-slate-100" aria-hidden="true">
                            <div class="h-full rounded-full bg-brand-600" style=(format!("width: {}%", bar_percent(*count, most)))></div>
                        </div>
                    </li>
                }
            </ul>
        </section>
    })
}

/// "Pixel 9 · Android 16 · 1.2.0 (12) · screen profile".
fn device(sample: &ErrorSample) -> String {
    let report = &sample.report;
    let mut parts = Vec::new();
    parts.extend(report.model.clone());
    parts.push(match &report.os_version {
        Some(version) => format!("{} {version}", Platform::label(report.platform)),
        None => report.platform.label().to_owned(),
    });
    parts.push(match report.build {
        Some(build) => format!("{} ({build})", report.app_version),
        None => report.app_version.clone(),
    });
    parts.extend(
        report
            .screen
            .as_ref()
            .map(|screen| format!("screen {screen}")),
    );
    parts.join(" · ")
}

/// The newest reports; the first one is open.
#[component]
async fn reports(cx: &Cx, samples: &[ErrorSample]) -> Result<impl View> {
    Ok(view! {
        <section class=(CARD)>
            <h2 class="text-sm font-semibold">"Latest reports"</h2>
            <p class="mt-1 text-xs text-slate-500">"The newest " (MAX_SAMPLES.to_string()) " are kept. Emails, tokens and phone numbers are masked."</p>
            <div class="mt-3 divide-y divide-slate-100">
                #[key(sample.id.as_u128())]
                for (position, sample) in samples.iter().enumerate() {
                    <details open=(position == 0) class="py-1">
                        <summary class="cursor-pointer py-2 text-sm break-words">
                            <span class="font-medium">(date_time(sample.report.occurred_at))</span>
                            <span class="text-slate-500">" · " (device(sample))</span>
                        </summary>
                        <p class="text-sm break-words whitespace-pre-wrap">(sample.report.message.as_str())</p>
                        if let Some(stack) = &sample.report.stack_trace {
                            <pre class="mt-2 mb-2 max-h-96 overflow-auto rounded-lg bg-slate-900 p-3 text-xs leading-5 text-slate-100" tabindex="0" aria-label="Stack trace">(stack.as_str())</pre>
                        } else {
                            <p class="mt-1 mb-2 text-xs text-slate-500">"No stack trace was sent."</p>
                        }
                    </details>
                }
            </div>
        </section>
    })
}

#[component]
async fn status_card(cx: &Cx, group: &ErrorGroup) -> Result<impl View> {
    let url = href!(set_status, error_id: group.id).resolve(cx);
    Ok(view! {
        error_status_card(
            status: group.status,
            changed_at: group.status_changed_at,
            changed_by: group.status_changed_by.as_deref(),
            opened_again: "a new version still has it",
            url: url.as_str(),
            can_manage: can(cx, MANAGE),
            note: "A resolved error opens again when a new app version has it. An ignored one is still counted, but sends no alerts."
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
    let service = &state(cx).app_errors;
    service.set_status(&actor, id, status).await.or_http()?;
    let details = service.details(&actor, id).await.or_http()?;
    fragment(cx, view! { status_card(group: &details.group) }).await
}

#[route(POST "./delete")]
pub async fn delete(cx: &Cx) -> Result<Response> {
    require_manage(cx)?;
    let actor = signed_in(cx).actor();
    state(cx)
        .app_errors
        .delete(&actor, *error_id(cx)?)
        .await
        .or_http()?;
    navigate(cx, &href!(index).resolve(cx))
}
