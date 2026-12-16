//! `GET /admin/outgoing-calls/rows`: table rows for the current filters, plus
//! an infinite-scroll trigger for the next page. Returned without a layout.

use app_domain::{outgoing_calls::OutgoingCall, server_errors};
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{CallsQuery, HEADERS, duration};
use crate::{
    app::admin::server_errors as errors_page,
    auth::{can, signed_in},
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<CallsQuery>(cx)?;
    fragment(cx, view! { call_rows(query: query) }).await
}

/// "OK 200", "Failed 503", "Failed" without an answer.
fn result(call: &OutgoingCall) -> (String, Tone) {
    let (word, tone) = if call.error.is_some() {
        ("Failed", Tone::Danger)
    } else {
        ("OK", Tone::Success)
    };
    let label = call
        .status
        .map_or_else(|| word.to_owned(), |status| format!("{word} {status}"));
    (label, tone)
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn call_rows(cx: &Cx, query: &CallsQuery) -> Result<impl View> {
    let page = state(cx)
        .outgoing_calls
        .list(&signed_in(cx).actor(), &query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        let next = CallsQuery {
            cursor: Some(cursor),
            ..query.clone()
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);
    let sees_errors = can(cx, server_errors::permissions::VIEW);

    Ok(view! {
        if page.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No calls here."
                </td>
            </tr>
        }
        #[key(call.id.as_u128())]
        for call in &page.items {
            let when = date_time(call.started_at);
            let took = duration(call.duration_ms);
            let (label, tone) = result(call);
            let errors_url = (sees_errors && call.error.is_some())
                .then_some(call.request_id)
                .flatten()
                .map(|id| {
                    href!(errors_page::index)
                        .query(errors_page::ErrorsQuery {
                            q: Some(id.to_string()),
                            ..errors_page::ErrorsQuery::default()
                        })
                        .resolve(cx)
                });
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <p class="font-medium text-slate-900">(call.operation.provider().label()) " · " (call.operation.label())</p>
                    if let Some(error) = &call.error {
                        <p class="mt-0.5 text-sm break-words text-rose-700">(error.as_str())</p>
                    }
                    if let Some(place) = &call.place {
                        <p class="mt-0.5 text-xs break-all text-slate-500">(place.as_str())</p>
                    }
                    if let Some(id) = call.request_id {
                        <p class="mt-0.5 text-xs break-all text-slate-500">
                            "request "
                            if let Some(url) = &errors_url {
                                <a href=(url.as_str()) class="font-mono text-brand-700 hover:underline">(id.to_string())</a>
                            } else {
                                <span class="font-mono">(id.to_string())</span>
                            }
                        </p>
                    }
                    <div class=(format!("mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-slate-500 {PHONE_ONLY}"))>
                        badge(label: label.as_str(), tone: tone)
                        <span>(took.as_str())</span>
                        <span>(when.as_str())</span>
                    </div>
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap {SECONDARY_CELL}"))>badge(label: label.as_str(), tone: tone)</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap tabular-nums text-slate-600 {SECONDARY_CELL}"))>(took.as_str())</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(when.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
