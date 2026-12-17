//! `GET /admin/web-analytics?days=`: visits of the public website, its
//! pages, where visitors come from and clicks on the store buttons.

use app_core::error::AppResult;
use app_domain::{
    app_status::Platform,
    shared::Period,
    web_analytics::{
        permissions::VIEW,
        settings::{COLLECTING, KEEP_DAYS},
    },
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params},
    view::{View, view},
};

use crate::{
    auth::signed_in,
    dashboard::{Card, Chart, DashboardPart, Group, Summary},
    http::ResultExt,
    state::state,
    ui::{
        StatusTab, Tone, alert, day_chart, number, page_header, pill_tabs, share_list, stat_card,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "web_analytics",
    nav: &[crate::modules::NavEntry {
        label: "Web analytics",
        section: crate::modules::NavSection::Monitoring,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On the dashboard ([`crate::dashboard`]).
pub const DASHBOARD: DashboardPart = DashboardPart {
    module: MODULE,
    group: Group::Usage,
    load: |cx| Box::pin(summary(cx)),
};

async fn summary(cx: &Cx) -> AppResult<Summary> {
    let app = state(cx);
    if !app.settings.snapshot().await?.bool(&COLLECTING) {
        return Ok(Summary::default());
    }
    let period = Period::default();
    let report = app
        .web_analytics
        .report(&signed_in(cx).actor(), period)
        .await?;
    let days = format!("last {} days", period.days());
    let today = format!("{days}, {} today", number(report.visits_today));
    Ok(Summary {
        cards: vec![
            Card::new("Website visits", number(report.visits), today),
            Card::new("Store button clicks", number(report.clicks), days),
        ],
        chart: Some(Chart {
            title: "Visits per day",
            days: report.days,
            distinct: false,
        }),
    })
}

#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct WebQuery {
    /// 7, 30 (the default) or 90.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<String>,
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let period: Period = query_params::<WebQuery>(cx)?
        .days
        .as_deref()
        .map_or(Ok(Period::default()), str::parse)
        .or_http()?;
    let report = state(cx)
        .web_analytics
        .report(&signed_in(cx).actor(), period)
        .await
        .or_http()?;
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let collecting = settings.bool(&COLLECTING);
    let keep_days = settings.int(&KEEP_DAYS);

    let periods: Vec<StatusTab> = Period::ALL
        .into_iter()
        .map(|other| {
            let days = (other != Period::default()).then(|| other.days().to_string());
            let url = href!(index).query(WebQuery { days }).resolve(cx);
            (format!("{} days", other.days()), url, other == period)
        })
        .collect();
    let stores: Vec<(String, u64)> = report
        .stores
        .into_iter()
        .map(|(name, clicks)| {
            let label = name
                .parse()
                .map_or(name, |platform: Platform| platform.label().to_owned());
            (label, clicks)
        })
        .collect();
    let note = |what: &str| format!("{what}, last {} days", period.days());
    let (views, visits, clicks) = (note("Page views"), note("Visits"), note("Clicks"));
    let hint = format!("last {} days", period.days());

    Ok(view! {
        page_header(title: "Web analytics", subtitle: Some("Visits of the public website. Days are in UTC."))
        if !collecting {
            <div class="mb-4">alert(message: "Counting is off, so nothing new is stored. Turn it on in Settings → Web analytics.", tone: Tone::Warning)</div>
        }
        <div class="mb-6">pill_tabs(label: "Period", tabs: &periods)</div>
        <div class="grid grid-cols-2 gap-4 lg:grid-cols-4">
            stat_card(label: "Visits today", value: number(report.visits_today))
            stat_card(label: "Visits", value: number(report.visits), hint: Some(hint.as_str()))
            stat_card(label: "Page views", value: number(report.views), hint: Some(hint.as_str()))
            stat_card(label: "Store button clicks", value: number(report.clicks), hint: Some(hint.as_str()))
        </div>
        <div class="mt-6">day_chart(title: "Visits per day", days: &report.days)</div>
        <div class="mt-6 grid items-start gap-6 md:grid-cols-2 lg:grid-cols-3">
            share_list(title: "Top pages", note: &views, rows: &report.pages)
            share_list(title: "First pages", note: &visits, rows: &report.entries)
            share_list(title: "Sources", note: &visits, rows: &report.sources)
            share_list(title: "Campaigns", note: &visits, rows: &report.campaigns)
            share_list(title: "Store buttons", note: &clicks, rows: &stores)
        </div>
        <p class="mt-4 text-xs leading-5 text-slate-500">
            "A visit is a page opened from outside the site, so one person can make many. The server counts pages without cookies or visitor IDs and leaves out known robots and browsers that ask not to be tracked. Counts appear within seconds and are kept for " (keep_days.to_string()) " days."
        </p>
    })
}
