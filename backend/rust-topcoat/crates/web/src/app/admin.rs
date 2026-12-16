//! The signed-in area. `admin` is a route *group*: it adds no URL segment,
//! but its layer and layout wrap every page below it.
//!
//! - [`require_admin`] runs before every handler in the group, resolves the
//!   session once and puts the admin into the context (or redirects to sign-in).
//! - [`layout`] wraps pages in the sidebar shell.

pub mod admins;
pub mod app_status;
pub mod audit_logs;
pub mod banners;
pub mod devices;
pub mod emails;
pub mod faqs;
pub mod features;
pub mod jobs;
pub mod legal;
pub mod media;
pub mod notices;
pub mod pages;
pub mod profile;
pub mod push;
pub mod roles;
pub mod settings;
pub mod users;

use topcoat::{
    Result,
    context::Cx,
    router::{Body, Next, Slot, href, layer, layout, page, response::Response},
    view::{View, view},
};

use app_domain::{
    admins::permissions as admins_perm, app_status::permissions as app_status_perm,
    audit::permissions as audit_perm, users::permissions as users_perm,
};

use crate::{
    app::auth::login,
    auth::{SignedIn, can, current_admin, signed_in},
    http::{ResultExt, navigate},
    state::state,
    ui::{admin_shell, data_table, empty_state, page_header, stat_card},
};

#[layer]
async fn require_admin(cx: &Cx, body: Body, next: Next<'_>) -> Result<Response> {
    match current_admin(cx).await? {
        Some(admin) => next.run(&cx.with(SignedIn(admin)), body).await,
        None => navigate(cx, &href!(login::page).resolve(cx)),
    }
}

#[layout]
async fn layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    Ok(view! {
        admin_shell(admin: signed_in(cx), (slot))
    })
}

/// The dashboard in the sidebar ([`crate::modules`]). Every admin may open it.
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "dashboard",
    nav: &[crate::modules::NavEntry {
        label: "Dashboard",
        section: crate::modules::NavSection::Overview,
        permission: None,
        href: |cx| href!(dashboard).resolve(cx),
        exact: true,
    }],
};

const RECENT_ACTIVITY: u32 = 8;

/// `GET /`: KPIs and the latest audit entries. Every admin may open it;
/// each part shows only when the admin's role can view that feature.
#[page]
pub async fn dashboard(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let stats = if can(cx, users_perm::VIEW) {
        Some(app.users.stats().await.or_http()?)
    } else {
        None
    };
    let recent = if can(cx, audit_perm::VIEW) {
        Some(app.audit.recent(RECENT_ACTIVITY).await.or_http()?)
    } else {
        None
    };
    let maintenance = if can(cx, app_status_perm::VIEW) {
        Some(app.app_status.maintenance().await.or_http()?)
    } else {
        None
    };
    let pending_admins = if can(cx, admins_perm::VIEW) {
        app.admins.pending_count().await.or_http()?
    } else {
        0
    };

    Ok(view! {
        page_header(title: "Dashboard", subtitle: Some("An overview of your app."))

        if pending_admins > 0 {
            <a href=(href!(admins::index)) class="mb-6 flex items-center justify-between rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900 hover:bg-amber-100">
                <span>(pending_banner(pending_admins))</span>
                <span class="font-semibold">"Review →"</span>
            </a>
        }

        <div class="grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4">
            if let Some(stats) = &stats {
                stat_card(label: "Total users", value: stats.total.to_string())
                stat_card(label: "Active", value: stats.active.to_string())
                stat_card(label: "Suspended", value: stats.suspended.to_string())
            }
            if let Some(maintenance) = &maintenance {
                stat_card(
                    label: "Maintenance",
                    value: if maintenance.enabled { "On" } else { "Off" },
                    hint: Some("Shown to every app user while on."),
                )
            }
        </div>

        if let Some(recent) = &recent {
            <section class="mt-10">
                <h2 class="mb-3 text-lg font-semibold">"Recent activity"</h2>
                if recent.is_empty() {
                    empty_state(title: "No activity yet", message: "Admin actions will appear here.")
                } else {
                    data_table(columns: &audit_logs::HEADERS, body_id: "recent-activity",
                        #[key(entry.id.as_u128())]
                        for entry in recent {
                            audit_logs::rows::audit_row(entry: entry)
                        }
                    )
                }
            </section>
        }

        if stats.is_none() && recent.is_none() && maintenance.is_none() {
            empty_state(
                title: "Nothing to show yet",
                message: "Your role does not include any dashboard data. Ask an owner if you need more access.",
            )
        }
    })
}

fn pending_banner(count: u64) -> String {
    if count == 1 {
        "1 admin account is waiting for approval.".to_owned()
    } else {
        format!("{count} admin accounts are waiting for approval.")
    }
}
