//! `GET /admin/banners/rows`: table rows for the current tabs, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{BannersQuery, HEADERS, banner_id};
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::{
        PHONE_ONLY, SECONDARY_CELL, badge, banner_thumb, load_more_row, schedule_dates,
        schedule_tone,
    },
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<BannersQuery>(cx)?;
    fragment(cx, view! { banner_rows(query: &query) }).await
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn banner_rows(cx: &Cx, query: &BannersQuery) -> Result<impl View> {
    let app = state(cx);
    let banners = app
        .banners
        .list(&query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let now = app.banners.now();
    let locales = &app.site.locales;
    let default = locales.default_locale().clone();
    let next_url = banners.next_cursor.clone().map(|cursor| {
        let next = BannersQuery {
            cursor: Some(cursor),
            ..query.clone()
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if banners.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No banners here."
                </td>
            </tr>
        }
        #[key(banner.id.as_u128())]
        for banner in &banners.items {
            let status = banner.status(now);
            let clicks = banner.clicks.to_string();
            let details = format!(
                "{} · {} · {}",
                schedule_dates(banner.starts_at, banner.ends_at),
                banner.platform_names(),
                banner.placement.label(),
            );
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <div class="flex items-center gap-3">
                        banner_thumb(image_url: banner.image_url.get(&default, locales))
                        <div class="min-w-0">
                            <a href=(href!(banner_id::edit, banner_id: banner.id)) class="font-medium text-slate-900 hover:text-brand-700">
                                (banner.title.get(&default, locales))
                            </a>
                            <p class="mt-0.5 text-xs text-slate-500">(details.as_str())</p>
                            <p class=(format!("mt-1 flex flex-wrap items-center gap-2 text-xs text-slate-500 {PHONE_ONLY}"))>
                                badge(label: status.label(), tone: schedule_tone(status))
                                (clicks.as_str()) " clicks"
                            </p>
                        </div>
                    </div>
                </td>
                <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>badge(label: status.label(), tone: schedule_tone(status))</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-600 {SECONDARY_CELL}"))>(banner.placement.label())</td>
                <td class=(format!("px-4 py-3 text-slate-600 tabular-nums {SECONDARY_CELL}"))>(banner.priority.to_string())</td>
                <td class=(format!("px-4 py-3 text-slate-600 tabular-nums {SECONDARY_CELL}"))>(clicks.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
