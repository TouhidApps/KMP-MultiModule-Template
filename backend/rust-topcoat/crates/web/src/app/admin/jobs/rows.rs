//! `GET /jobs/rows`: one page of job rows plus the infinite-scroll trigger.

use app_domain::jobs::{Job, JobStatus, permissions};
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{ACTION_BUTTON, HEADERS, JobsQuery, NOTICE_TARGET, job_id, status_tone};
use crate::{
    auth::can,
    http::{ResultExt, fragment},
    state::state,
    ui::{SECONDARY_CELL, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<JobsQuery>(cx)?;
    fragment(cx, view! { job_rows(query: query) }).await
}

#[component]
pub async fn job_rows(cx: &Cx, query: &JobsQuery) -> Result<impl View> {
    let jobs = state(cx)
        .jobs
        .list(&query.filter(), &query.page()?)
        .await
        .or_http()?;
    let next_url = jobs.next_cursor.clone().map(|cursor| {
        let next = JobsQuery {
            status: query.status.clone(),
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if jobs.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No jobs here."
                </td>
            </tr>
        }
        #[key(job.id.as_u128())]
        for job in &jobs.items {
            job_row(job: job)
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

#[component]
async fn job_row(cx: &Cx, job: &Job) -> Result<impl View> {
    let catalog = state(cx).jobs.catalog();
    let can_manage = can(cx, permissions::MANAGE);
    let id = job.id;
    let timing = match job.status {
        JobStatus::Queued => format!("Runs {}", date_time(job.run_at)),
        JobStatus::Running => job.locked_until.map_or_else(
            || "Running".to_owned(),
            |until| format!("Lease until {}", date_time(until)),
        ),
        _ => job.finished_at.map_or_else(
            || "—".to_owned(),
            |at| format!("Finished {}", date_time(at)),
        ),
    };

    Ok(view! {
        <tr>
            <td class="px-4 py-3 align-top">
                <p class="font-medium">(catalog.label(&job.kind))</p>
                <p class="font-mono text-xs break-all text-slate-500">(id.to_string())</p>
            </td>
            <td class="px-4 py-3 align-top">
                badge(label: job.status.label(), tone: status_tone(job.status))
                <p class="mt-1 text-xs text-slate-500">
                    "Attempt " (job.attempts.to_string()) " of " (job.max_attempts.to_string())
                </p>
                if let Some(error) = &job.last_error {
                    <p class="mt-1 max-w-xs text-xs break-words text-rose-700">(error.as_str())</p>
                }
            </td>
            <td class=(format!("px-4 py-3 align-top whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(date_time(job.created_at))</td>
            <td class=(format!("px-4 py-3 align-top whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(timing)</td>
            <td class="px-4 py-3 text-right align-top">
                if can_manage && matches!(job.status, JobStatus::Dead | JobStatus::Cancelled) {
                    <button type="button" hx-post=(href!(job_id::retry, job_id: id)) hx-target=(NOTICE_TARGET) class=(ACTION_BUTTON)>"Retry"</button>
                }
                if can_manage && job.status == JobStatus::Queued {
                    <button
                        type="button"
                        hx-post=(href!(job_id::cancel, job_id: id))
                        hx-target=(NOTICE_TARGET)
                        hx-confirm="Cancel this job? It will not run."
                        class=(ACTION_BUTTON)
                    >"Cancel"</button>
                }
            </td>
        </tr>
    })
}
