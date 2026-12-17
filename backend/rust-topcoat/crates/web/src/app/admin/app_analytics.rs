//! `GET /admin/app-analytics?days=&platform=`: active installs, top screens,
//! clicks and events, and which platforms and versions people use.

use app_core::error::AppResult;
use app_domain::{
    app_analytics::{
        EventCount,
        permissions::VIEW,
        settings::{COLLECTING, KEEP_DAYS},
    },
    app_status::Platform,
    shared::Period,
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
    key: "app_analytics",
    nav: &[crate::modules::NavEntry {
        label: "App analytics",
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
    let report = app
        .app_analytics
        .report(&signed_in(cx).actor(), Period::default(), None)
        .await?;
    let today = format!("last 30 days, {} today", number(report.active_today));
    Ok(Summary {
        cards: vec![Card::new(
            "Active installs",
            number(report.active_month),
            today,
        )],
        chart: Some(Chart {
            title: "Active installs per day",
            days: report.days,
            distinct: true,
        }),
    })
}

#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct AnalyticsQuery {
    /// 7, 30 (the default) or 90.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
}

impl AnalyticsQuery {
    fn new(period: Period, platform: Option<Platform>) -> Self {
        Self {
            days: (period != Period::default()).then(|| period.days().to_string()),
            platform: platform.map(|platform| platform.as_str().to_owned()),
        }
    }

    fn period(&self) -> Result<Period> {
        self.days
            .as_deref()
            .map_or(Ok(Period::default()), str::parse)
            .or_http()
    }

    fn platform(&self) -> Result<Option<Platform>> {
        self.platform
            .as_deref()
            .filter(|platform| !platform.is_empty())
            .map(str::parse)
            .transpose()
            .or_http()
    }
}

fn tab(cx: &Cx, label: String, query: AnalyticsQuery, current: bool) -> StatusTab {
    (label, href!(index).query(query).resolve(cx), current)
}

/// Rows for a list, each named by `name`.
fn rows(counts: &[EventCount], name: impl Fn(&EventCount) -> String) -> Vec<(String, u64)> {
    counts.iter().map(|row| (name(row), row.count)).collect()
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<AnalyticsQuery>(cx)?;
    let (period, platform) = (query.period()?, query.platform()?);
    let report = state(cx)
        .app_analytics
        .report(&signed_in(cx).actor(), period, platform)
        .await
        .or_http()?;
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let collecting = settings.bool(&COLLECTING);
    let keep_days = settings.int(&KEEP_DAYS);

    let periods: Vec<StatusTab> = Period::ALL
        .into_iter()
        .map(|other| {
            let label = format!("{} days", other.days());
            tab(
                cx,
                label,
                AnalyticsQuery::new(other, platform),
                other == period,
            )
        })
        .collect();
    let platforms: Vec<StatusTab> = std::iter::once(None)
        .chain(Platform::ALL.into_iter().map(Some))
        .map(|other| {
            let label = other.map_or("All platforms", Platform::label).to_owned();
            tab(
                cx,
                label,
                AnalyticsQuery::new(period, other),
                other == platform,
            )
        })
        .collect();

    let views_label = format!("Screens opened, {} days", period.days());
    let screens = rows(&report.screens, |row| row.key.screen.clone());
    let clicks = rows(&report.clicks, |row| {
        format!("{} / {}", row.key.screen, row.key.element)
    });
    let events = rows(&report.events, |row| row.key.name.clone());
    let by_platform: Vec<_> = report
        .platforms
        .iter()
        .map(|(platform, installs)| (platform.label().to_owned(), *installs))
        .collect();
    let versions: Vec<_> = report
        .versions
        .iter()
        .map(|row| {
            let name = format!("{} {}", row.platform.label(), row.app_version);
            (name, row.installs)
        })
        .collect();
    let note = |what: &str| format!("{what}, last {} days", period.days());
    let (opened, clicked, happened) = (note("Times opened"), note("Clicks"), note("Times"));
    let installs = note("Active installs");

    Ok(view! {
        page_header(title: "App analytics", subtitle: Some("How many installs use the app, and what they do in it. Days are in UTC."))
        if !collecting {
            <div class="mb-4">alert(message: "Collecting is off, so nothing new is counted. Turn it on in Settings → App analytics.", tone: Tone::Warning)</div>
        }
        <div class="mb-6 flex flex-wrap gap-3">
            pill_tabs(label: "Period", tabs: &periods)
            pill_tabs(label: "Platform", tabs: &platforms)
        </div>
        <div class="grid grid-cols-2 gap-4 lg:grid-cols-4">
            stat_card(label: "Active today", value: number(report.active_today), hint: Some("installs"))
            stat_card(label: "Active, 7 days", value: number(report.active_week), hint: Some("installs, each counted once"))
            stat_card(label: "Active, 30 days", value: number(report.active_month), hint: Some("installs, each counted once"))
            stat_card(label: &views_label, value: number(report.screen_views))
        </div>
        <div class="mt-6">day_chart(title: "Active installs per day", days: &report.days, distinct: true)</div>
        <div class="mt-6 grid items-start gap-6 md:grid-cols-2 lg:grid-cols-3">
            share_list(title: "Top screens", note: &opened, rows: &screens)
            share_list(title: "Top clicks", note: &clicked, rows: &clicks)
            share_list(title: "Top events", note: &happened, rows: &events)
            share_list(title: "Platforms", note: &installs, rows: &by_platform)
            share_list(title: "App versions", note: &installs, rows: &versions)
        </div>
        <p class="mt-4 text-xs text-slate-500">"Only counts are kept, for " (keep_days.to_string()) " days. Nothing here links to a user."</p>
    })
}
