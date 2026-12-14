//! `GET /audit-logs/rows`: one page of audit rows plus the infinite-scroll trigger.

use app_domain::audit::AuditEntry;
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{AuditQuery, HEADERS};
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<AuditQuery>(cx)?;
    fragment(cx, view! { audit_rows(query: query) }).await
}

#[component]
pub async fn audit_rows(cx: &Cx, query: &AuditQuery) -> Result<impl View> {
    let entries = state(cx)
        .audit
        .list(&query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = entries.next_cursor.clone().map(|cursor| {
        let next = AuditQuery {
            action: query.action.clone(),
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if entries.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No audit entries yet."
                </td>
            </tr>
        }
        #[key(entry.id.as_u128())]
        for entry in &entries.items {
            audit_row(entry: entry)
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

/// One entry, also used by the dashboard's "Recent activity".
#[component]
pub async fn audit_row(cx: &Cx, entry: &AuditEntry) -> Result<impl View> {
    let target = entry.target.as_deref().unwrap_or("—");
    Ok(view! {
        <tr>
            <td class="px-4 py-3 align-top whitespace-nowrap text-slate-500">(date_time(entry.created_at))</td>
            <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>(entry.actor_email.as_str())</td>
            <td class="px-4 py-3">
                badge(label: entry.action.label(), tone: Tone::Info)
                <p class=(format!("mt-1 text-xs break-all text-slate-500 {PHONE_ONLY}"))>(entry.actor_email.as_str())</p>
            </td>
            <td class=(format!("px-4 py-3 font-mono text-xs text-slate-500 {SECONDARY_CELL}"))>(target)</td>
        </tr>
    })
}
