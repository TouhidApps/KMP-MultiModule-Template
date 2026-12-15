//! `GET /users/rows`: table rows for the current search, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use app_domain::users::UserStatus;
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{HEADERS, UsersQuery, export_link, user_id};
use crate::{
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, Tone, badge, date_time, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<UsersQuery>(cx)?;
    let can_export = crate::auth::can(cx, app_domain::users::permissions::EXPORT);
    fragment(
        cx,
        view! {
            user_rows(query: &query)
            // Keeps the export link on the current filters (htmx out-of-band).
            if can_export {
                <template>
                    export_link(query: &query, oob: true)
                </template>
            }
        },
    )
    .await
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn user_rows(cx: &Cx, query: &UsersQuery) -> Result<impl View> {
    let users = state(cx)
        .users
        .list(&query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = users.next_cursor.clone().map(|cursor| {
        let next = UsersQuery {
            q: query.q.clone(),
            status: query.status.clone(),
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if users.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No users match your search."
                </td>
            </tr>
        }
        #[key(user.id.as_u128())]
        for user in &users.items {
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <p class="font-medium break-all">(user.display_name())</p>
                    <p class="text-xs break-all text-slate-500">(user.email.as_str())</p>
                    <div class=(format!("mt-1.5 {PHONE_ONLY}"))>
                        badge(label: user.status.label(), tone: status_tone(user.status))
                    </div>
                </td>
                <td class=(format!("px-4 py-3 {SECONDARY_CELL}"))>
                    badge(label: user.status.label(), tone: status_tone(user.status))
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(date_time(user.created_at))</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>
                    (user.last_sign_in_at.map_or_else(|| "Never".to_owned(), date_time))
                </td>
                <td class="px-4 py-3 text-right">
                    <a href=(href!(user_id::detail, user_id: user.id)) class="-mr-2 inline-flex min-h-11 items-center px-2 text-sm font-medium text-brand-600 hover:text-brand-700 sm:min-h-0">"View"</a>
                </td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

#[must_use]
pub fn status_tone(status: UserStatus) -> Tone {
    match status {
        UserStatus::Active => Tone::Success,
        UserStatus::Suspended => Tone::Danger,
    }
}
