//! `GET /users/{user_id}`: one user: profile, how they sign in, status
//! (suspend / reactivate), signed-in devices (sign out everywhere), app
//! installs and the latest sign-ins.
//!
//! The action buttons post with htmx and swap only their card, so the rest
//! of the page stays as it is.

use app_domain::users::{
    AppUser, UserStatus,
    account::{AccountOverview, SIGN_IN_HISTORY_DAYS, SignInEvent},
};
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
    let app = state(cx);
    let user = app.users.get(*user_id(cx)?).await.or_http()?;
    let overview = app.accounts.overview(user.id).await.or_http()?;
    let history = app.accounts.sign_in_history(user.id).await.or_http()?;
    let ways = sign_in_ways(&overview);
    let last_sign_in = user
        .last_sign_in_at
        .map_or_else(|| "Never".to_owned(), date_time);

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
                detail_row(term: "Last sign-in", value: last_sign_in)
                detail_row(term: "Signs in with", value: ways)
            </dl>
            <div class="space-y-6">
                status_card(user: &user, notice: None)
                sessions_card(user_id: user.id, signed_in: overview.signed_in_devices, notice: None)
            </div>
        </div>
        if crate::auth::can(cx, app_domain::devices::permissions::VIEW) {
            devices_card(user_id: user.id)
        }
        history_card(history: &history)
    })
}

/// "Password, Google" from what the account has; "Emailed code" always works.
fn sign_in_ways(overview: &AccountOverview) -> String {
    let mut ways = Vec::new();
    if overview.has_password {
        ways.push("Password");
    }
    ways.push("Emailed code");
    ways.extend(overview.providers.iter().map(|provider| provider.label()));
    ways.join(", ")
}

/// The latest sign-ins, newest first.
#[component]
async fn history_card(cx: &Cx, history: &[SignInEvent]) -> Result<impl View> {
    Ok(view! {
        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <div class="flex flex-wrap items-baseline justify-between gap-2">
                <h2 class="text-sm font-semibold">"Sign-in history"</h2>
                <p class="text-xs text-slate-500">"Latest 20 · kept for " (SIGN_IN_HISTORY_DAYS.to_string()) " days · token refreshes not listed"</p>
            </div>
            if history.is_empty() {
                <p class="mt-2 text-sm text-slate-500">"No sign-ins in the last " (SIGN_IN_HISTORY_DAYS.to_string()) " days."</p>
            } else {
                <ul class="mt-3 divide-y divide-slate-100">
                    #[key(event.id.as_u128())]
                    for event in history {
                        <li class="grid gap-1 py-3 sm:grid-cols-4 sm:gap-4">
                            <p class="text-sm whitespace-nowrap">(date_time(event.at))</p>
                            <p class="text-sm font-medium">(event.method.label())</p>
                            <p class="font-mono text-xs text-slate-600 sm:text-sm">(event.ip.as_deref().unwrap_or("Unknown address"))</p>
                            <p class="truncate text-xs text-slate-500" title=(event.user_agent.as_deref().unwrap_or_default())>
                                (event.user_agent.as_deref().unwrap_or("Unknown app"))
                            </p>
                        </li>
                    }
                </ul>
            }
        </section>
    })
}

#[route(POST "./sign-out-everywhere")]
pub async fn sign_out_everywhere(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let id = *user_id(cx)?;
    let accounts = &state(cx).accounts;
    accounts.sign_out_everywhere(&actor, id).await.or_http()?;
    let signed_in = accounts.overview(id).await.or_http()?.signed_in_devices;
    fragment(
        cx,
        view! { sessions_card(user_id: id, signed_in: signed_in, notice: Some("Signed out on every device.")) },
    )
    .await
}

/// How many devices are signed in, and the button that signs them all out.
#[component]
async fn sessions_card(
    cx: &Cx,
    user_id: Uuid,
    signed_in: u64,
    notice: Option<&str>,
) -> Result<impl View> {
    let can_write = crate::auth::can(cx, app_domain::users::permissions::MANAGE);
    let summary = match signed_in {
        0 => "Not signed in anywhere.".to_owned(),
        1 => "Signed in on 1 device.".to_owned(),
        count => format!("Signed in on {count} devices."),
    };
    let action_url = href!(sign_out_everywhere, user_id: user_id).resolve(cx);
    Ok(view! {
        <section id="sessions-card" class="space-y-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
            <h2 class="text-sm font-semibold">"Sign-ins"</h2>
            if let Some(notice) = notice {
                alert(message: notice, tone: Tone::Success)
            }
            <p class="text-sm text-slate-600">(summary)</p>
            if can_write && signed_in > 0 {
                <button
                    type="button"
                    hx-post=(action_url.as_str())
                    hx-target="#sessions-card"
                    hx-swap="outerHTML"
                    hx-confirm="Sign this user out on every device? They can sign in again."
                    class="w-full rounded-lg px-4 py-3 text-sm font-semibold ring-1 sm:py-2 ring-slate-300 hover:bg-slate-50"
                >
                    "Sign out everywhere"
                </button>
            }
        </section>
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
