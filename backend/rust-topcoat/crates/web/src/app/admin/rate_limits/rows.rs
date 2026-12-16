//! `GET /admin/rate-limits/rows`: rows of refused calls, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{HEADERS, LimitsQuery, caller_name};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, date_time, load_more_row, number},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<LimitsQuery>(cx)?;
    fragment(cx, view! { blocked_rows(query: query) }).await
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn blocked_rows(cx: &Cx, query: &LimitsQuery) -> Result<impl View> {
    let page = state(cx)
        .rate_limits
        .blocked(&signed_in(cx).actor(), Some(query.kind()?), &query.page()?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        let next = LimitsQuery {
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
                    "No call was refused."
                </td>
            </tr>
        }
        #[key(blocked.id.as_u128())]
        for blocked in &page.items {
            let when = date_time(blocked.last_at);
            let times = format!("{}×", number(blocked.times));
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3 text-sm">
                    caller_name(caller: &blocked.caller)
                    <div class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>
                        <p class="break-words">(blocked.route.as_str())</p>
                        <p class="mt-0.5">(times.as_str()) " · " (when.as_str())</p>
                    </div>
                </td>
                <td class=(format!("px-4 py-3 break-words text-slate-600 {SECONDARY_CELL}"))>(blocked.route.as_str())</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap tabular-nums text-slate-600 {SECONDARY_CELL}"))>(times.as_str())</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(when.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
