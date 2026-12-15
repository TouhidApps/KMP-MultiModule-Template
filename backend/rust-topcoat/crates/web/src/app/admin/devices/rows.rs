//! `GET /admin/devices/rows`: table rows for the current search, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.
//! `POST /admin/devices/mark`: marks or unmarks a test device and answers
//! with its row.

use app_core::error::AppError;
use app_domain::devices::{Device, permissions::MANAGE};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, query_params, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{DevicesQuery, HEADERS};
use crate::{
    app::admin::users::user_id,
    auth::{can, signed_in},
    http::{ResultExt, fragment, to_http},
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
            test: query.test.clone(),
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
            device_row(device: device)
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

/// `POST ./mark` with `device` and `marked` (`true` or `false`).
#[route(POST "./mark")]
pub async fn mark(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    let id = value("device")
        .and_then(|id| Uuid::parse_str(id).ok())
        .ok_or_else(|| to_http(AppError::NotFound))?;
    let marked = value("marked") == Some("true");
    let actor = signed_in(cx).actor();
    let device = state(cx)
        .devices
        .set_test_marked(&actor, id, marked)
        .await
        .or_http()?;
    fragment(cx, view! { device_row(device: &device) }).await
}

/// One device. Admins who may mark test devices get a button that swaps
/// this row.
#[component]
async fn device_row(cx: &Cx, device: &Device) -> Result<impl View> {
    let row_id = format!("device-{}", device.id);
    let target = format!("#{row_id}");
    let mark_url = href!(mark).resolve(cx);
    let can_mark = can(cx, MANAGE);
    let next_mark = if device.test_marked { "false" } else { "true" };
    let device_id = device.id.to_string();
    let mark_label = if device.test_marked {
        "Unmark test device"
    } else {
        "Mark as test device"
    };
    Ok(view! {
        <tr id=(row_id.as_str()) class="hover:bg-slate-50">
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
                <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                    if device.push_token.is_some() {
                        badge(label: "Push on", tone: Tone::Success)
                    } else {
                        badge(label: "No push", tone: Tone::Neutral)
                    }
                    if device.test_build {
                        badge(label: "Test build", tone: Tone::Warning)
                    }
                    if device.test_marked {
                        badge(label: "Test device", tone: Tone::Warning)
                    }
                    if can_mark {
                        <form method="post" action=(mark_url.as_str()) hx-post=(mark_url.as_str()) hx-target=(target.as_str()) hx-swap="outerHTML">
                            <input type="hidden" name="device" value=(device_id.as_str())>
                            <input type="hidden" name="marked" value=(next_mark)>
                            <button type="submit" class="rounded px-1.5 py-0.5 text-xs font-medium text-brand-600 hover:bg-brand-50 hover:text-brand-700">(mark_label)</button>
                        </form>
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
    })
}
