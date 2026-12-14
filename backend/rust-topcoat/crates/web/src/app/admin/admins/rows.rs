//! `GET /admins/rows`: one page of admin rows plus the infinite-scroll trigger.

use app_domain::auth::{Admin, AdminStatus};
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{AdminsQuery, HEADERS, admin_id};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<AdminsQuery>(cx)?;
    fragment(cx, view! { admin_rows(query: query) }).await
}

#[component]
pub async fn admin_rows(cx: &Cx, query: &AdminsQuery) -> Result<impl View> {
    let admins = state(cx).admins.list(&query.page()?).await.or_http()?;
    let next_url = admins.next_cursor.clone().map(|cursor| {
        href!(rows)
            .query(AdminsQuery {
                cursor: Some(cursor),
            })
            .resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        #[key(admin.id.as_u128())]
        for admin in &admins.items {
            admin_row(admin: admin)
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

/// One admin. The action buttons replace this row with the updated one.
#[component]
pub async fn admin_row(cx: &Cx, admin: &Admin) -> Result<impl View> {
    let me = signed_in(cx);
    let can_act = me.role.can_write() && me.id != admin.id;
    let id = admin.id;
    let action = match admin.status {
        AdminStatus::Pending => Some((
            href!(admin_id::approve, admin_id: id).resolve(cx),
            "Approve",
            "Approve this account? They will be able to sign in as a viewer.",
            "bg-brand-600 text-white hover:bg-brand-700",
        )),
        AdminStatus::Active => Some((
            href!(admin_id::disable, admin_id: id).resolve(cx),
            "Disable",
            "Disable this account? They will be signed out at once.",
            "text-rose-700 ring-1 ring-rose-200 hover:bg-rose-50",
        )),
        AdminStatus::Disabled => Some((
            href!(admin_id::enable, admin_id: id).resolve(cx),
            "Enable",
            "Enable this account again?",
            "ring-1 ring-slate-300 hover:bg-slate-50",
        )),
    }
    .filter(|_| can_act);

    Ok(view! {
        <tr class="hover:bg-slate-50">
            <td class="px-4 py-3">
                <p class="font-medium break-all">(admin.name.as_str())</p>
                <p class="text-xs break-all text-slate-500">(admin.email.as_str())</p>
                <div class=(format!("mt-1.5 flex items-center gap-2 {PHONE_ONLY}"))>
                    badge(label: admin.status.label(), tone: status_tone(admin.status))
                    <span class="text-xs text-slate-500 capitalize">(admin.role.as_str())</span>
                </div>
            </td>
            <td class=(format!("px-4 py-3 text-slate-600 capitalize {SECONDARY_CELL}"))>(admin.role.as_str())</td>
            <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>badge(label: admin.status.label(), tone: status_tone(admin.status))</td>
            <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(date_time(admin.created_at))</td>
            <td class="px-4 py-3 text-right">
                if let Some((url, label, confirm, classes)) = &action {
                    <button
                        type="button"
                        hx-post=(url.as_str())
                        hx-target="closest tr"
                        hx-swap="outerHTML"
                        hx-confirm=(*confirm)
                        class=(format!("rounded-lg px-3 py-3 text-sm font-semibold sm:py-2 sm:text-xs whitespace-nowrap {classes}"))
                    >(*label)</button>
                } else if me.id == admin.id {
                    <span class="text-xs text-slate-400">"You"</span>
                }
            </td>
        </tr>
    })
}

#[must_use]
pub fn status_tone(status: AdminStatus) -> Tone {
    match status {
        AdminStatus::Pending => Tone::Warning,
        AdminStatus::Active => Tone::Success,
        AdminStatus::Disabled => Tone::Danger,
    }
}
