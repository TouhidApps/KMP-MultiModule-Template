//! `GET /admin/push/rows`: table rows for the current status tab, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{HEADERS, PushQuery, push_id, results, status_tone};
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<PushQuery>(cx)?;
    fragment(cx, view! { push_rows(query: query) }).await
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn push_rows(cx: &Cx, query: &PushQuery) -> Result<impl View> {
    let app = state(cx);
    let pushes = app
        .push
        .list(&query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let next_url = pushes.next_cursor.clone().map(|cursor| {
        let next = PushQuery {
            status: query.status.clone(),
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if pushes.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No pushes here."
                </td>
            </tr>
        }
        #[key(push.id.as_u128())]
        for push in &pushes.items {
            let audience = push.audience.summary(locales);
            let outcome = results(push);
            let written = date_time(push.created_at);
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <a href=(href!(push_id::show, push_id: push.id)) class="font-medium text-slate-900 hover:text-brand-700">
                        (push.title.get(&default, locales))
                    </a>
                    <p class="mt-0.5 text-xs text-slate-500">"Written " (written.as_str()) " · " (push.action.summary())</p>
                    <div class=(format!("mt-1.5 flex flex-wrap gap-1.5 {PHONE_ONLY}"))>
                        badge(label: push.status.label(), tone: status_tone(push.status))
                    </div>
                    <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>(audience.as_str()) " · " (outcome.as_str())</p>
                </td>
                <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>badge(label: push.status.label(), tone: status_tone(push.status))</td>
                <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>(audience.as_str())</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-600 {SECONDARY_CELL}"))>(outcome.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
