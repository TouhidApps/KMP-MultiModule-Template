//! `GET /admin/server-errors/rows`: table rows for the current filters, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use app_domain::server_errors::ServerErrorGroup;
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{ErrorsQuery, HEADERS, error_id};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, error_tone, load_more_row},
};

/// Characters of the message shown in the list.
const TITLE_CHARS: usize = 160;

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<ErrorsQuery>(cx)?;
    fragment(cx, view! { error_rows(query: query) }).await
}

/// `GET /admin/users/{user_id} · request failed`.
fn details(group: &ServerErrorGroup) -> String {
    [group.place.as_deref(), group.event.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn error_rows(cx: &Cx, query: &ErrorsQuery) -> Result<impl View> {
    let page = state(cx)
        .server_errors
        .list(&signed_in(cx).actor(), &query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        let next = ErrorsQuery {
            cursor: Some(cursor),
            ..query.clone()
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if page.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No errors here."
                </td>
            </tr>
        }
        #[key(group.id.as_u128())]
        for group in &page.items {
            let seen = date_time(group.last_seen_at);
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <div class="flex flex-wrap items-center gap-2">
                        <a href=(href!(error_id::show, error_id: group.id)) class="font-medium break-all text-slate-900 hover:text-brand-700">(group.title(TITLE_CHARS))</a>
                        if group.panic {
                            badge(label: "Panic", tone: Tone::Danger)
                        }
                    </div>
                    <p class="mt-0.5 text-xs break-all text-slate-500">(details(group))</p>
                    <p class="mt-0.5 font-mono text-xs break-all text-slate-500">(group.location.as_str())</p>
                    <div class=(format!("mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-slate-500 {PHONE_ONLY}"))>
                        badge(label: group.status.label(), tone: error_tone(group.status))
                        <span>(group.recent.to_string()) " in 24 h · " (group.total.to_string()) " in all"</span>
                        <span>(seen.as_str())</span>
                    </div>
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap {SECONDARY_CELL}"))>badge(label: group.status.label(), tone: error_tone(group.status))</td>
                <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(group.recent.to_string())</td>
                <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(group.total.to_string())</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(seen.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
