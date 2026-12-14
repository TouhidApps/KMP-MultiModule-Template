//! `GET /admin/devices/rows`: table rows for the current search, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{DevicesQuery, HEADERS};
use crate::{
    app::admin::users::user_id,
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<DevicesQuery>(cx)?;
    fragment(cx, view! { device_rows(query: query) }).await
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn device_rows(cx: &Cx, query: &DevicesQuery) -> Result<impl View> {
    let devices = state(cx)
        .devices
        .list(&query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = devices.next_cursor.clone().map(|cursor| {
        let next = DevicesQuery {
            q: query.q.clone(),
            platform: query.platform.clone(),
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if devices.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No devices match your search."
                </td>
            </tr>
        }
        #[key(device.id.as_u128())]
        for device in &devices.items {
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <p class="font-medium">(device.model.as_deref().unwrap_or("Unknown model"))</p>
                    <p class="text-xs text-slate-500">
                        (device.platform.label())
                        if let Some(os) = &device.os_version {
                            " " (os.as_str())
                        }
                        if let Some(locale) = &device.locale {
                            " · " (locale.as_str())
                        }
                    </p>
                    <div class="mt-1.5 flex flex-wrap gap-1.5">
                        if device.push_token.is_some() {
                            badge(label: "Push on", tone: Tone::Success)
                        } else {
                            badge(label: "No push", tone: Tone::Neutral)
                        }
                    </div>
                    <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>
                        (device.app_version.as_str()) " (" (device.build.to_string()) ") · " (date_time(device.last_seen_at))
                    </p>
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap {SECONDARY_CELL}"))>
                    (device.app_version.as_str())
                    <span class="text-slate-500">" (" (device.build.to_string()) ")"</span>
                </td>
                <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>
                    match (device.user_id, &device.user_email) {
                        (Some(id), Some(email)) => {
                            <a href=(href!(user_id::detail, user_id: id)) class="break-all text-brand-600 hover:text-brand-700">(email.as_str())</a>
                        }
                        _ => {
                            <span class="text-slate-400">"Signed out"</span>
                        }
                    }
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(date_time(device.last_seen_at))</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}
