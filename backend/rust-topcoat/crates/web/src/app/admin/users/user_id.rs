//! `GET /users/{user_id}`: one user, with suspend / reactivate actions.
//!
//! The action buttons post with htmx and swap only the status card, so the
//! rest of the page stays as it is.

use app_domain::users::{AppUser, UserStatus};
use topcoat::{
    Result,
    context::Cx,
    router::{href, module_param, page, response::Response, route},
    view::{View, component, view},
};
use uuid::Uuid;

use super::{index, rows::status_tone};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{Tone, alert, badge, date_time, page_header},
};

module_param!(pub user_id: Uuid else not_found);

#[page]
pub async fn detail(cx: &Cx) -> Result<impl View> {
    let user = state(cx).users.get(*user_id(cx)?).await.or_http()?;

    Ok(view! {
        page_header(title: user.display_name(), subtitle: Some(user.email.as_str()),
            <a href=(href!(index)) class="inline-flex min-h-11 items-center text-sm font-medium text-slate-600 hover:text-slate-900 sm:min-h-0">"← All users"</a>
        )
        <div class="grid gap-6 lg:grid-cols-3">
            <dl class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6 lg:col-span-2">
                detail_row(term: "User ID", value: user.id.to_string())
                detail_row(term: "Email", value: user.email.clone())
                detail_row(term: "Name", value: user.name.clone().unwrap_or_else(|| "—".to_owned()))
                detail_row(term: "Joined", value: date_time(user.created_at))
            </dl>
            status_card(user: &user, notice: None)
        </div>
        if crate::auth::can(cx, app_domain::devices::permissions::VIEW) {
            devices_card(user_id: user.id)
        }
    })
}

/// The user's app installs, newest first. Only for admins who may see devices.
#[component]
async fn devices_card(cx: &Cx, user_id: Uuid) -> Result<impl View> {
    let devices = state(cx).devices.for_user(user_id).await.or_http()?;

    Ok(view! {
        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <h2 class="text-sm font-semibold">"Devices"</h2>
            if devices.is_empty() {
                <p class="mt-2 text-sm text-slate-500">"Not signed in on any device right now."</p>
            } else {
                <ul class="mt-3 divide-y divide-slate-100">
                    #[key(device.id.as_u128())]
                    for device in &devices {
                        <li class="flex flex-wrap items-center justify-between gap-2 py-3">
                            <div>
                                <p class="text-sm font-medium">(device.model.as_deref().unwrap_or("Unknown model"))</p>
                                <p class="text-xs text-slate-500">(device.summary()) " · seen " (date_time(device.last_seen_at))</p>
                            </div>
                            if device.push_token.is_some() {
                                badge(label: "Push on", tone: Tone::Success)
                            } else {
                                badge(label: "No push", tone: Tone::Neutral)
                            }
                        </li>
                    }
                </ul>
            }
        </section>
    })
}

#[route(POST "./suspend")]
pub async fn suspend(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let user = state(cx)
        .users
        .suspend(&actor, *user_id(cx)?)
        .await
        .or_http()?;
    fragment(
        cx,
        view! { status_card(user: &user, notice: Some("User suspended.")) },
    )
    .await
}

#[route(POST "./reactivate")]
pub async fn reactivate(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let user = state(cx)
        .users
        .reactivate(&actor, *user_id(cx)?)
        .await
        .or_http()?;
    fragment(
        cx,
        view! { status_card(user: &user, notice: Some("User reactivated.")) },
    )
    .await
}

#[component]
async fn detail_row(cx: &Cx, term: &str, #[into] value: String) -> Result<impl View> {
    Ok(view! {
        <div class="grid gap-1 border-b border-slate-100 py-3 last:border-0 sm:grid-cols-3 sm:gap-4">
            <dt class="text-sm font-medium text-slate-500">(term)</dt>
            <dd class="text-sm break-all sm:col-span-2">(value)</dd>
        </div>
    })
}

#[component]
async fn status_card(cx: &Cx, user: &AppUser, notice: Option<&str>) -> Result<impl View> {
    let can_write = crate::auth::can(cx, app_domain::users::permissions::MANAGE);
    let id: Uuid = user.id;
    let (action_url, action_label, confirm) = match user.status {
        UserStatus::Active => (
            href!(suspend, user_id: id).resolve(cx),
            "Suspend user",
            "Suspend this user? They will be signed out of the app.",
        ),
        UserStatus::Suspended => (
            href!(reactivate, user_id: id).resolve(cx),
            "Reactivate user",
            "Reactivate this user?",
        ),
    };

    Ok(view! {
        <section id="status-card" class="space-y-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <div class="flex items-center justify-between">
                <h2 class="text-sm font-semibold">"Status"</h2>
                badge(label: user.status.label(), tone: status_tone(user.status))
            </div>
            if let Some(notice) = notice {
                alert(message: notice, tone: Tone::Success)
            }
            if can_write {
                <button
                    type="button"
                    hx-post=(action_url.as_str())
                    hx-target="#status-card"
                    hx-swap="outerHTML"
                    hx-confirm=(confirm)
                    class="w-full rounded-lg px-4 py-3 text-sm font-semibold ring-1 sm:py-2 ring-slate-300 hover:bg-slate-50"
                >
                    (action_label)
                </button>
            } else {
                <p class="text-xs text-slate-500">"Viewers cannot change users."</p>
            }
        </section>
    })
}
