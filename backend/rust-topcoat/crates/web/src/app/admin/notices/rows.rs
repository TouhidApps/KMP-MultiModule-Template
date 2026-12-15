//! `GET /admin/notices/rows`: table rows for the current status tab, plus
//! an infinite-scroll trigger for the next page. Returned without a layout.

use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{HEADERS, NoticesQuery, notice_id, severity_tone, shows};
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, badge, load_more_row, schedule_tone},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<NoticesQuery>(cx)?;
    fragment(cx, view! { notice_rows(query: query) }).await
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn notice_rows(cx: &Cx, query: &NoticesQuery) -> Result<impl View> {
    let app = state(cx);
    let notices = app
        .notices
        .list(&query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let now = app.notices.now();
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let next_url = notices.next_cursor.clone().map(|cursor| {
        let next = NoticesQuery {
            status: query.status.clone(),
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if notices.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No notices here."
                </td>
            </tr>
        }
        #[key(notice.id.as_u128())]
        for notice in &notices.items {
            let status = notice.status(now);
            let dates = shows(notice);
            let platforms = notice.platform_names();
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <a href=(href!(notice_id::edit, notice_id: notice.id)) class="font-medium text-slate-900 hover:text-brand-700">
                        (notice.title.get(&default, locales))
                    </a>
                    <div class="mt-1.5 flex flex-wrap gap-1.5">
                        badge(label: notice.severity.label(), tone: severity_tone(notice.severity))
                        <span class=(PHONE_ONLY)>badge(label: status.label(), tone: schedule_tone(status))</span>
                    </div>
                    <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>(dates.as_str()) " · " (platforms.as_str())</p>
                </td>
                <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>badge(label: status.label(), tone: schedule_tone(status))</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-600 {SECONDARY_CELL}"))>(dates.as_str())</td>
                <td class=(format!("px-4 py-3 text-slate-600 {SECONDARY_CELL}"))>(platforms.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
