//! `GET /jobs`: background jobs and schedules.
//!
//! - Counts per status, then every schedule with its next run, a "Run now"
//!   button and pause / resume.
//! - The job list, newest first, filterable by status, with retry (failed or
//!   cancelled jobs) and cancel (jobs not started yet).
//!
//! Actions post with htmx and reload the page (`HX-Redirect`), so counts,
//! schedules and the list stay consistent. When an action no longer applies
//! (the job already started), the reason shows in `#jobs-notice` instead. See `docs/features/jobs.md`.

pub mod job_id;
pub mod rows;

use app_core::{
    error::{AppError, AppResult},
    pagination::PageRequest,
};
use app_domain::jobs::{JobFilter, JobStatus, ScheduleView, permissions};
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, query_params, response::Response, route},
    view::{View, component, view},
};

use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{
        Column, Tone, alert, badge, data_table, date_time, page_header, relative_or_never,
        stat_card,
    },
};

crate::auth::permission_layer!(permissions::VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "jobs",
    nav: &[crate::modules::NavEntry {
        label: "Background jobs",
        section: crate::modules::NavSection::Monitoring,
        permission: Some(permissions::VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On phones the creation time and timing hide; the status keeps the error.
pub(crate) const HEADERS: [Column; 5] = [
    Column::main("Job"),
    Column::main("Status"),
    Column::secondary("Created"),
    Column::secondary("Timing"),
    Column::main(""),
];
const PAGE_SIZE: u32 = 30;
/// Classes of the small action buttons in rows and schedule cards.
/// Where action buttons put a refusal ("already running").
pub(crate) const NOTICE_TARGET: &str = "#jobs-notice";

/// Reloads the page after an action, or shows why it was refused.
pub(crate) async fn action_outcome(cx: &Cx, result: AppResult<()>) -> Result<Response> {
    match result {
        Ok(()) => navigate(cx, &href!(index).resolve(cx)),
        Err(AppError::Conflict(message)) => {
            fragment(
                cx,
                view! { alert(message: message.as_str(), tone: Tone::Danger) },
            )
            .await
        }
        Err(other) => Err(to_http(other)),
    }
}

pub(crate) const ACTION_BUTTON: &str = "inline-flex min-h-11 items-center rounded-lg px-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:min-h-0 sm:py-1.5";

#[query_params(error = bad_request)]
#[derive(Serialize, Default)]
pub struct JobsQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl JobsQuery {
    fn filter(&self) -> JobFilter {
        JobFilter {
            status: self.status.as_deref().and_then(JobStatus::parse),
            kind: None,
        }
    }

    fn page(&self) -> topcoat::Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

#[must_use]
pub(crate) fn status_tone(status: JobStatus) -> Tone {
    match status {
        JobStatus::Queued => Tone::Info,
        JobStatus::Running => Tone::Warning,
        JobStatus::Succeeded => Tone::Success,
        JobStatus::Dead => Tone::Danger,
        JobStatus::Cancelled => Tone::Neutral,
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<JobsQuery>(cx)?;
    let selected = query.status.clone().unwrap_or_default();
    let jobs = &state(cx).jobs;
    let counts = jobs.counts().await.or_http()?;
    let schedules = jobs.schedules().await.or_http()?;

    Ok(view! {
        page_header(
            title: "Background jobs",
            subtitle: Some("Work done outside requests, retried on failure, and the schedules that start it."),
        )

        <div id="jobs-notice" class="mb-4 empty:hidden" aria-live="polite"></div>

        <div class="mb-8 grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-5">
            #[key(status.as_str())]
            for (status, count) in counts {
                stat_card(label: status.label(), value: count.to_string())
            }
        </div>

        <section class="mb-8">
            <h2 class="mb-3 text-lg font-semibold">"Schedules"</h2>
            <p class="mb-4 text-sm text-slate-500">"Times are UTC. Paused schedules do not catch up on runs they missed."</p>
            <div class="grid gap-4 lg:grid-cols-2">
                #[key(schedule.def.kind)]
                for schedule in &schedules {
                    schedule_card(schedule: schedule)
                }
            </div>
        </section>

        <h2 class="mb-3 text-lg font-semibold">"Jobs"</h2>
        <form
            class="mb-4"
            hx-get=(href!(rows::rows))
            hx-trigger="change"
            hx-target="#job-rows"
            hx-swap="innerHTML"
        >
            <select
                name="status"
                aria-label="Filter by status"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(selected.is_empty())>"All statuses"</option>
                for status in JobStatus::ALL {
                    <option value=(status.as_str()) selected=(selected == status.as_str())>(status.label())</option>
                }
            </select>
        </form>

        data_table(columns: &HEADERS, body_id: "job-rows",
            rows::job_rows(query: query)
        )
    })
}

#[component]
async fn schedule_card(cx: &Cx, schedule: &ScheduleView) -> Result<impl View> {
    let can_manage = can(cx, permissions::MANAGE);
    let enabled = schedule.state.as_ref().is_none_or(|state| state.enabled);
    let next = schedule
        .state
        .as_ref()
        .filter(|state| state.enabled)
        .map_or_else(|| "—".to_owned(), |state| date_time(state.next_run_at));
    let last = relative_or_never(schedule.state.as_ref().and_then(|state| state.last_run_at));
    let toggle = if enabled { "false" } else { "true" };

    Ok(view! {
        <div class="card-lift space-y-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-5">
            <div class="flex items-start justify-between gap-3">
                <div>
                    <p class="font-semibold">(schedule.label)</p>
                    <p class="text-sm text-slate-500">(schedule.def.describe()) " (UTC) · " <code class="text-xs">(schedule.def.cron)</code></p>
                </div>
                if enabled {
                    badge(label: "Active", tone: Tone::Success)
                } else {
                    badge(label: "Paused", tone: Tone::Neutral)
                }
            </div>
            <dl class="grid grid-cols-2 gap-2 text-sm">
                <div><dt class="text-slate-500">"Next run"</dt><dd>(next)</dd></div>
                <div><dt class="text-slate-500">"Last run"</dt><dd>(last)</dd></div>
            </dl>
            if can_manage {
                <div class="flex flex-wrap gap-2">
                    <form hx-post=(href!(run_now)) hx-target=(NOTICE_TARGET)>
                        <input type="hidden" name="kind" value=(schedule.def.kind) />
                        <button type="submit" class=(ACTION_BUTTON)>"Run now"</button>
                    </form>
                    <form hx-post=(href!(set_schedule)) hx-target=(NOTICE_TARGET)>
                        <input type="hidden" name="kind" value=(schedule.def.kind) />
                        <input type="hidden" name="enabled" value=(toggle) />
                        <button type="submit" class=(ACTION_BUTTON)>
                            if enabled { "Pause" } else { "Resume" }
                        </button>
                    </form>
                </div>
            }
        </div>
    })
}

#[derive(Debug, Deserialize)]
pub struct KindForm {
    kind: String,
}

/// Queues a scheduled job now.
#[route(POST "./run")]
pub async fn run_now(cx: &Cx, Form(form): Form<KindForm>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    action_outcome(cx, state(cx).jobs.run_now(&actor, &form.kind).await).await
}

#[derive(Debug, Deserialize)]
pub struct ScheduleForm {
    kind: String,
    enabled: bool,
}

/// Pauses or resumes a schedule.
#[route(POST "./schedule")]
pub async fn set_schedule(cx: &Cx, Form(form): Form<ScheduleForm>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let result = state(cx)
        .jobs
        .set_schedule_enabled(&actor, &form.kind, form.enabled)
        .await;
    action_outcome(cx, result).await
}
