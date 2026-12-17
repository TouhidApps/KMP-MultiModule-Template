//! The signed-in area. `admin` is a route *group*: it adds no URL segment,
//! but its layer and layout wrap every page below it.
//!
//! - [`require_admin`] runs before every handler in the group, resolves the
//!   session once and puts the admin into the context (or redirects to sign-in).
//! - [`layout`] wraps pages in the sidebar shell.

pub mod admins;
pub mod app_analytics;
pub mod app_errors;
pub mod app_status;
pub mod audit_logs;
pub mod backups;
pub mod banners;
pub mod devices;
pub mod emails;
pub mod faqs;
pub mod features;
pub mod feedback;
pub mod jobs;
pub mod landing;
pub mod legal;
pub mod login_analytics;
pub mod media;
pub mod notices;
pub mod outgoing_calls;
pub mod pages;
pub mod profile;
pub mod push;
pub mod rate_limits;
pub mod roles;
pub mod server_errors;
pub mod settings;
pub mod system_health;
pub mod users;
pub mod web_analytics;

use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, Method, Next, Slot, href, layer, layout, page, request::method, response::Response,
    },
    view::{View, component, view},
};

use app_domain::{
    admins::permissions as admins_perm,
    audit::permissions as audit_perm,
    feedback::{FeedbackStatus, permissions as feedback_perm},
};

use crate::{
    app::auth::login,
    auth::{SignedIn, can, current_admin, signed_in},
    dashboard::{Card, Chart, Group, Loaded, load},
    http::{ResultExt, navigate},
    state::state,
    ui::{Tone, admin_shell, badge, data_table, day_chart, empty_state, page_header},
};

#[layer]
async fn require_admin(cx: &Cx, body: Body, next: Next<'_>) -> Result<Response> {
    match current_admin(cx).await? {
        Some(admin) => {
            let response = next.run(&cx.with(SignedIn(admin)), body).await?;
            // Any change may be on the landing page (its content, FAQs, store
            // links, settings): the next visit renders it again.
            let status = response.status();
            if method(cx) != Method::GET && (status.is_success() || status.is_redirection()) {
                state(cx).landing_cache.changed();
            }
            Ok(response)
        }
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

/// `GET /admin`: the cards of every feature ([`crate::dashboard`]) and the
/// latest audit entries. Every admin may open it; each part shows only when
/// the admin's role can view that feature.
#[page]
pub async fn dashboard(cx: &Cx) -> Result<impl View> {
    let loaded = load(cx).await;
    let recent = if can(cx, audit_perm::VIEW) {
        let recent = state(cx).audit.recent(RECENT_ACTIVITY).await.or_http()?;
        Some(recent)
    } else {
        None
    };
    let is_empty = loaded.is_empty() && recent.is_none();

    Ok(view! {
        page_header(title: "Dashboard", subtitle: Some("An overview of your app."))

        waiting()

        <div class="space-y-8">
            for group in Group::ALL {
                group_section(group: group, loaded: &loaded)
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

        if is_empty {
            empty_state(
                title: "Nothing to show yet",
                message: "Your role does not include any dashboard data. Ask an owner if you need more access.",
            )
        }
    })
}

/// The cards of one group, then its charts. Nothing without cards.
#[component]
async fn group_section(cx: &Cx, group: Group, loaded: &[Loaded]) -> Result<impl View> {
    let parts: Vec<&Loaded> = loaded.iter().filter(|part| part.group == group).collect();
    let charts: Vec<&Chart> = parts
        .iter()
        .filter_map(|part| part.summary.chart.as_ref())
        .collect();
    Ok(view! {
        if !parts.is_empty() {
            <section>
                <h2 class="mb-3 text-lg font-semibold">(group.heading())</h2>
                <div class="grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4">
                    for part in &parts {
                        for card in &part.summary.cards {
                            kpi_card(card: card, url: part.url.as_str())
                        }
                    }
                </div>
                if !charts.is_empty() {
                    <div class="mt-4 grid gap-4 lg:grid-cols-2">
                        for chart in &charts {
                            day_chart(title: chart.title, days: &chart.days, distinct: chart.distinct)
                        }
                    </div>
                }
            </section>
        }
    })
}

/// Opens the page the number comes from.
#[component]
async fn kpi_card(cx: &Cx, card: &Card, url: &str) -> Result<impl View> {
    let border = if card.needs_look {
        "border-amber-300"
    } else {
        "border-slate-200"
    };
    Ok(view! {
        <a
            href=(url)
            data-kpi=""
            class=(format!("card-lift block rounded-xl border bg-white p-4 shadow-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand-600 sm:p-5 {border}"))
        >
            <div class="flex flex-wrap items-center justify-between gap-x-2 gap-y-1">
                <p class="text-sm font-medium text-slate-500">(card.label)</p>
                if card.needs_look {
                    badge(label: "Check", tone: Tone::Warning)
                }
            </div>
            <p class="mt-2 text-xl font-semibold tracking-tight sm:text-2xl">(card.value.as_str())</p>
            <p class="mt-1 text-xs text-slate-500">(card.hint.as_str())</p>
        </a>
    })
}

/// What waits for someone, one link each: admin registrations and new
/// feedback. Each shows only to admins who may open it.
#[component]
async fn waiting(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let mut links: Vec<(String, String)> = Vec::new();
    if can(cx, admins_perm::VIEW) {
        let pending = app.admins.pending_count().await.or_http()?;
        if pending > 0 {
            links.push((href!(admins::index).resolve(cx), pending_banner(pending)));
        }
    }
    if can(cx, feedback_perm::VIEW) {
        let counts = app
            .feedback
            .counts(&signed_in(cx).actor())
            .await
            .or_http()?;
        let new = counts
            .iter()
            .find(|(status, _)| *status == FeedbackStatus::New)
            .map_or(0, |(_, count)| *count);
        if new > 0 {
            let url = href!(feedback::index)
                .query(feedback::FeedbackQuery {
                    status: Some(FeedbackStatus::New.as_str().to_owned()),
                    ..feedback::FeedbackQuery::default()
                })
                .resolve(cx);
            links.push((url, feedback_banner(new)));
        }
    }
    Ok(view! {
        for (url, text) in &links {
            <a href=(url.as_str()) class="mb-6 flex items-center justify-between rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900 hover:bg-amber-100">
                <span>(text.as_str())</span>
                <span class="font-semibold">"Review →"</span>
            </a>
        }
    })
}

fn feedback_banner(count: u64) -> String {
    if count == 1 {
        "1 new feedback message.".to_owned()
    } else {
        format!("{count} new feedback messages.")
    }
}

fn pending_banner(count: u64) -> String {
    if count == 1 {
        "1 admin account is waiting for approval.".to_owned()
    } else {
        format!("{count} admin accounts are waiting for approval.")
    }
}
