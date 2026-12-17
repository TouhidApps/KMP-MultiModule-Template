//! `GET /admin/rate-limits?days=&kind=`: API calls per day, the callers with
//! the most of them, and the calls that were refused, latest first.
//! `rate_limits/rows.rs` has the rows of the refused calls.

pub mod rows;

use app_core::{error::AppResult, pagination::PageRequest};
use app_domain::{
    rate_limits::{
        BUSY_CALLS_PER_HOUR, CallTally, Caller, CallerKind,
        permissions::VIEW,
        settings::{BLOCKING, KEEP_DAYS, PER_ADDRESS, PER_INSTALL, PER_USER},
    },
    settings::permissions::MANAGE as MANAGE_SETTINGS,
    shared::Period,
    users::permissions::VIEW as VIEW_USERS,
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params},
    view::{View, component, view},
};
use uuid::Uuid;

use crate::{
    app::admin::{settings as settings_page, users::user_id},
    auth::{can, signed_in},
    dashboard::{Card, DashboardPart, Group, Summary},
    http::ResultExt,
    state::state,
    ui::{
        Column, PHONE_ONLY, SECONDARY_CELL, StatusTab, TEXT_LINK, Tone, alert, data_table,
        day_chart, number, page_header, pill_tabs, stat_card,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "rate_limits",
    nav: &[crate::modules::NavEntry {
        label: "Rate limits",
        section: crate::modules::NavSection::Monitoring,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On the dashboard ([`crate::dashboard`]).
pub const DASHBOARD: DashboardPart = DashboardPart {
    module: MODULE,
    group: Group::Health,
    load: |cx| Box::pin(summary(cx)),
};

async fn summary(cx: &Cx) -> AppResult<Summary> {
    let app = state(cx);
    if !app.settings.snapshot().await?.bool(&BLOCKING) {
        return Ok(Summary::default());
    }
    let period = Period::Week;
    let report = app
        .rate_limits
        .report(&signed_in(cx).actor(), CallerKind::default(), period)
        .await?;
    let hint = format!(
        "last {} days, of {}",
        period.days(),
        number(report.total.calls)
    );
    Ok(Card::new("Refused API calls", number(report.total.blocked), hint).into())
}

const TOP_HEADERS: [Column; 3] = [
    Column::main("Caller"),
    Column::secondary("Calls"),
    Column::secondary("Refused"),
];
/// On phones everything moves under the caller.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Caller"),
    Column::secondary("Call"),
    Column::secondary("Refused"),
    Column::secondary("Last time"),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct LimitsQuery {
    /// 7, 30 (the default) or 90; only for the numbers, not the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<String>,
    /// `address` (the default), `install` or `user`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl LimitsQuery {
    fn kind(&self) -> Result<CallerKind> {
        self.kind
            .as_deref()
            .map_or(Ok(CallerKind::default()), str::parse)
            .or_http()
    }

    fn period(&self) -> Result<Period> {
        self.days
            .as_deref()
            .map_or(Ok(Period::default()), str::parse)
            .or_http()
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

fn url_of(cx: &Cx, kind: CallerKind, period: Period) -> String {
    href!(index)
        .query(LimitsQuery {
            days: (period != Period::default()).then(|| period.days().to_string()),
            kind: (kind != CallerKind::default()).then(|| kind.as_str().to_owned()),
            cursor: None,
        })
        .resolve(cx)
}

/// The plural on the tabs.
fn tab_label(kind: CallerKind) -> &'static str {
    match kind {
        CallerKind::Address => "IP addresses",
        CallerKind::Install => "Installs",
        CallerKind::User => "Users",
    }
}

/// "0%", "<1%", "12%".
fn share(tally: CallTally) -> String {
    match (tally.blocked * 100).checked_div(tally.calls) {
        Some(0) if tally.blocked > 0 => "<1%".to_owned(),
        percent => format!("{}%", percent.unwrap_or(0)),
    }
}

/// The caller, linked to the user when the admin may see users.
#[component]
pub(crate) async fn caller_name(cx: &Cx, caller: &Caller) -> Result<impl View> {
    let url = (caller.kind == CallerKind::User && can(cx, VIEW_USERS))
        .then(|| Uuid::parse_str(&caller.id).ok())
        .flatten()
        .map(|id| href!(user_id::detail, user_id: id).resolve(cx));
    Ok(view! {
        if let Some(url) = &url {
            <a href=(url.as_str()) class="font-medium break-all text-brand-700 hover:underline">(caller.id.as_str())</a>
        } else {
            <p class="font-medium break-all text-slate-900">(caller.id.as_str())</p>
        }
        if caller.is_private_address() {
            <p class="mt-0.5 text-xs text-amber-700">"Private address, not limited. If it is your proxy, set TRUSTED_PROXIES."</p>
        }
    })
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<LimitsQuery>(cx)?;
    let (kind, period) = (query.kind()?, query.period()?);
    let report = state(cx)
        .rate_limits
        .report(&signed_in(cx).actor(), kind, period)
        .await
        .or_http()?;
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let limits = format!(
        "Limits a minute: {} per IP address, {} per install, {} per user.",
        settings.int(&PER_ADDRESS),
        settings.int(&PER_INSTALL),
        settings.int(&PER_USER),
    );
    let blocking = settings.bool(&BLOCKING);
    let keep_days = settings.int(&KEEP_DAYS);
    let settings_url = can(cx, MANAGE_SETTINGS).then(|| href!(settings_page::index).resolve(cx));

    let kinds: Vec<StatusTab> = CallerKind::ALL
        .into_iter()
        .map(|other| {
            let url = url_of(cx, other, period);
            (tab_label(other).to_owned(), url, other == kind)
        })
        .collect();
    let periods: Vec<StatusTab> = Period::ALL
        .into_iter()
        .map(|other| {
            let url = url_of(cx, kind, other);
            (format!("{} days", other.days()), url, other == period)
        })
        .collect();
    let hint = format!("last {} days", period.days());
    let calls: Vec<_> = report
        .days
        .iter()
        .map(|(day, sum)| (*day, sum.calls))
        .collect();
    let refused: Vec<_> = report
        .days
        .iter()
        .map(|(day, sum)| (*day, sum.blocked))
        .collect();

    Ok(view! {
        page_header(title: "Rate limits", subtitle: Some("Who calls the API most, and which calls were refused for being too many. Days are in UTC."))
        if !blocking {
            <div class="mb-6">alert(message: "Refusing is off in the settings: calls are only counted.", tone: Tone::Warning)</div>
        }
        <p class="mb-4 text-sm text-slate-600">
            (limits.as_str())
            if let Some(url) = &settings_url {
                " " <a href=(url.as_str()) class=(TEXT_LINK)>"Change in Settings"</a>
            }
        </p>
        <div class="mb-6">pill_tabs(label: "Period", tabs: &periods)</div>
        <div class="grid grid-cols-2 gap-4 lg:grid-cols-3">
            stat_card(label: "API calls", value: number(report.total.calls), hint: Some(hint.as_str()))
            stat_card(label: "Refused", value: number(report.total.blocked), hint: Some(hint.as_str()))
            stat_card(label: "Share refused", value: share(report.total), hint: Some(hint.as_str()))
        </div>
        <div class="mt-6 grid gap-6 lg:grid-cols-2">
            day_chart(title: "API calls per day", days: &calls)
            day_chart(title: "Refused calls per day", days: &refused)
        </div>
        <div class="mt-8 mb-4">pill_tabs(label: "Kind of caller", tabs: &kinds)</div>
        <h2 class="mb-3 text-base font-semibold">(format!("Top callers, {hint}"))</h2>
        data_table(columns: &TOP_HEADERS, body_id: "top-callers",
            top_rows(callers: &report.callers)
        )
        <p class="mt-3 text-xs leading-5 text-slate-500">
            (format!("Only hours with at least {BUSY_CALLS_PER_HOUR} calls or a refused one count here. Calls show up after about 10 seconds and are kept for {keep_days} days."))
        </p>
        <h2 class="mt-8 mb-3 text-base font-semibold">"Refused calls"</h2>
        data_table(columns: &HEADERS, body_id: "blocked-rows",
            rows::blocked_rows(query: query)
        )
    })
}

#[component]
async fn top_rows(cx: &Cx, callers: &[(Caller, CallTally)]) -> Result<impl View> {
    Ok(view! {
        if callers.is_empty() {
            <tr>
                <td colspan="3" class="px-4 py-10 text-center text-sm text-slate-500">
                    "No busy callers in these days."
                </td>
            </tr>
        }
        for (caller, tally) in callers {
            let calls = number(tally.calls);
            let refused = number(tally.blocked);
            let tone = if tally.blocked > 0 { "font-medium text-rose-700" } else { "text-slate-600" };
            <tr>
                <td class="px-4 py-3 text-sm">
                    caller_name(caller: caller)
                    <p class=(format!("mt-1 text-xs text-slate-500 {PHONE_ONLY}"))>
                        (calls.as_str()) " calls · " <span class=(tone)>(refused.as_str()) " refused"</span>
                    </p>
                </td>
                <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(calls.as_str())</td>
                <td class=(format!("px-4 py-3 tabular-nums {tone} {SECONDARY_CELL}"))>(refused.as_str())</td>
            </tr>
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_refused_calls_are_not_zero_percent() {
        for (calls, blocked, text) in [
            (0, 0, "0%"),
            (900, 0, "0%"),
            (900, 1, "<1%"),
            (50, 6, "12%"),
        ] {
            assert_eq!(share(CallTally { calls, blocked }), text);
        }
    }
}
