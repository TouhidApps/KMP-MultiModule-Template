//! `GET /admin/login-analytics/rows`: table rows for the current filters,
//! plus an infinite-scroll trigger for the next page. Returned without a
//! layout.

use app_domain::{
    login_analytics::{Attempt, Outcome},
    users,
};
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{HEADERS, LoginsQuery};
use crate::{
    app::admin::users::user_id,
    auth::{can, signed_in},
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<LoginsQuery>(cx)?;
    fragment(cx, view! { login_rows(query: query) }).await
}

fn tone(outcome: Outcome) -> Tone {
    if outcome.is_success() {
        Tone::Success
    } else if outcome.is_failure() {
        Tone::Danger
    } else {
        Tone::Neutral
    }
}

/// "203.0.113.7 · Android".
fn origin(attempt: &Attempt) -> String {
    let ip = attempt.ip.as_deref().unwrap_or("Unknown address");
    format!("{ip} · {}", attempt.device.label())
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn login_rows(cx: &Cx, query: &LoginsQuery) -> Result<impl View> {
    let page = state(cx)
        .login_analytics
        .list(&signed_in(cx).actor(), &query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        let next = LoginsQuery {
            cursor: Some(cursor),
            ..query.clone()
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);
    let sees_users = can(cx, users::permissions::VIEW);

    Ok(view! {
        if page.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No tries here."
                </td>
            </tr>
        }
        #[key(attempt.id.as_u128())]
        for attempt in &page.items {
            let when = date_time(attempt.at);
            let from = origin(attempt);
            let agent = attempt.user_agent.as_deref().unwrap_or("Unknown app");
            let who = attempt.email_hint.as_deref().unwrap_or("Unknown email");
            let tone = tone(attempt.outcome);
            let user_url = attempt
                .user_id
                .filter(|_| sees_users)
                .map(|id| href!(user_id::detail, user_id: id).resolve(cx));
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    if let Some(url) = &user_url {
                        <a href=(url.as_str()) class="font-medium break-all text-brand-700 hover:underline">(who)</a>
                    } else {
                        <p class="font-medium break-all text-slate-900">(who)</p>
                    }
                    <p class="mt-0.5 text-xs text-slate-500">(attempt.method.label())</p>
                    <div class=(format!("mt-1.5 space-y-1 text-xs text-slate-500 {PHONE_ONLY}"))>
                        badge(label: attempt.outcome.label(), tone: tone)
                        <p class="break-all">(from.as_str())</p>
                        <p class="break-all">(agent)</p>
                        <p>(when.as_str())</p>
                    </div>
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap {SECONDARY_CELL}"))>badge(label: attempt.outcome.label(), tone: tone)</td>
                <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>
                    <p class="whitespace-nowrap">(from.as_str())</p>
                    <p class="mt-0.5 max-w-xs truncate text-xs text-slate-500" title=(agent)>(agent)</p>
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(when.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
