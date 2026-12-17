//! `GET /admin/login-analytics?who=&days=&result=&q=`: tries to sign in, of
//! app users or admins. First the numbers of a period, with the sign-up
//! funnel of the app, then single tries, latest first. `q` takes a whole
//! email or IP address. `login_analytics/rows.rs` has the rows.

pub mod rows;

use app_core::{error::AppResult, pagination::PageRequest};
use app_domain::{
    login_analytics::{
        AttemptFilter, Audience, Funnel, ResultFilter, permissions::VIEW, settings::KEEP_DAYS,
    },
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
    dashboard::{Card, DashboardPart, Group, Summary},
    http::ResultExt,
    state::state,
    ui::{
        Column, StatusTab, data_table, day_chart, number, page_header, pill_tabs, share_list,
        stat_card,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "login_analytics",
    nav: &[crate::modules::NavEntry {
        label: "Login analytics",
        section: crate::modules::NavSection::Monitoring,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On the dashboard ([`crate::dashboard`]).
pub const DASHBOARD: DashboardPart = DashboardPart {
    module: MODULE,
    group: Group::People,
    load: |cx| Box::pin(summary(cx)),
};

/// Of app users.
async fn summary(cx: &Cx) -> AppResult<Summary> {
    let period = Period::default();
    let report = state(cx)
        .login_analytics
        .report(&signed_in(cx).actor(), Audience::App, period)
        .await?;
    let hint = format!(
        "last {} days, {} failed tries",
        period.days(),
        number(report.failed)
    );
    Ok(Card::new("Sign-ins", number(report.signed_in), hint).into())
}

/// On phones everything moves under the person.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Who"),
    Column::secondary("Result"),
    Column::secondary("From"),
    Column::secondary("When"),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct LoginsQuery {
    /// `app` (the default) or `admin`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    /// 7, 30 (the default) or 90; only for the numbers, not the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<String>,
    /// `signed_in` or `failed`; empty: all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl LoginsQuery {
    fn audience(&self) -> Result<Audience> {
        self.who
            .as_deref()
            .map_or(Ok(Audience::default()), str::parse)
            .or_http()
    }

    fn period(&self) -> Result<Period> {
        self.days
            .as_deref()
            .map_or(Ok(Period::default()), str::parse)
            .or_http()
    }

    fn filter(&self) -> Result<AttemptFilter> {
        let filter = AttemptFilter {
            audience: self.audience()?,
            result: self.result.as_deref().unwrap_or("").parse().or_http()?,
            ..AttemptFilter::default()
        };
        Ok(filter.searching(self.q.as_deref().unwrap_or_default()))
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// The link to the page for `audience` and `period`, without the filters of
/// the list.
fn url_of(cx: &Cx, audience: Audience, period: Period) -> String {
    href!(index)
        .query(LoginsQuery {
            who: (audience != Audience::default()).then(|| audience.as_str().to_owned()),
            days: (period != Period::default()).then(|| period.days().to_string()),
            ..LoginsQuery::default()
        })
        .resolve(cx)
}

fn percent(part: u64, of: u64) -> Option<u64> {
    (part * 100).checked_div(of)
}

/// The steps as rows, and a line that says what they mean.
fn funnel_rows(funnel: Funnel, days: u64) -> (Vec<(String, u64)>, String) {
    let rows = vec![
        ("Started".to_owned(), funnel.started),
        ("Sent details or code".to_owned(), funnel.entered),
        ("Got an account".to_owned(), funnel.created),
    ];
    let note = match percent(funnel.created, funnel.started) {
        Some(share) => {
            format!("People without an account, last {days} days: {share}% got one")
        }
        None => format!("People without an account, last {days} days"),
    };
    (rows, note)
}

fn owned(rows: Vec<(&'static str, u64)>) -> Vec<(String, u64)> {
    rows.into_iter()
        .map(|(name, count)| (name.to_owned(), count))
        .collect()
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<LoginsQuery>(cx)?;
    let filter = query.filter()?;
    let (audience, period) = (filter.audience, query.period()?);
    let report = state(cx)
        .login_analytics
        .report(&signed_in(cx).actor(), audience, period)
        .await
        .or_http()?;
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let keep_days = settings.int(&KEEP_DAYS);

    let people: Vec<StatusTab> = Audience::ALL
        .into_iter()
        .map(|other| {
            let url = url_of(cx, other, period);
            (other.label().to_owned(), url, other == audience)
        })
        .collect();
    let periods: Vec<StatusTab> = Period::ALL
        .into_iter()
        .map(|other| {
            let url = url_of(cx, audience, other);
            (format!("{} days", other.days()), url, other == period)
        })
        .collect();
    let hint = format!("last {} days", period.days());
    let (sign_ins, failures) = (format!("Sign-ins, {hint}"), format!("Failed tries, {hint}"));
    let rate = report
        .success_percent()
        .map_or_else(|| "–".to_owned(), |percent| format!("{percent}%"));
    let funnel = report
        .funnel
        .map(|funnel| funnel_rows(funnel, period.days()));
    let (methods, devices) = (owned(report.methods), owned(report.devices));
    let reasons = owned(report.reasons);
    let who = audience.as_str();
    let result = filter.result;
    let search = query.q.clone().unwrap_or_default();

    Ok(view! {
        page_header(title: "Login analytics", subtitle: Some("Who tries to sign in, how, and what goes wrong. Days are in UTC."))
        <div class="mb-4">pill_tabs(label: "Who", tabs: &people)</div>
        <div class="mb-6">pill_tabs(label: "Period", tabs: &periods)</div>
        <div class="grid grid-cols-2 gap-4 lg:grid-cols-4">
            stat_card(label: "Sign-ins", value: number(report.signed_in), hint: Some(hint.as_str()))
            stat_card(label: "Failed tries", value: number(report.failed), hint: Some(hint.as_str()))
            stat_card(label: "Success rate", value: rate, hint: Some("of sign-ins and failed tries"))
            if audience == Audience::App {
                stat_card(label: "New accounts", value: number(report.new_accounts), hint: Some(hint.as_str()))
            }
        </div>
        <div class="mt-6">day_chart(title: "Sign-ins per day", days: &report.days)</div>
        <div class="mt-6 grid items-start gap-6 md:grid-cols-2 lg:grid-cols-3">
            if let Some((rows, note)) = &funnel {
                share_list(title: "Sign-up", note: note.as_str(), rows: rows)
            }
            share_list(title: "Methods", note: &sign_ins, rows: &methods)
            share_list(title: "Devices", note: &sign_ins, rows: &devices)
            share_list(title: "Why tries fail", note: &failures, rows: &reasons)
            share_list(title: "IP addresses that fail most", note: &failures, rows: &report.addresses)
        </div>
        <h2 class="mt-8 mb-3 text-base font-semibold">"Latest tries"</h2>
        <form
            class="mb-4 flex flex-wrap gap-3"
            role="search"
            hx-get=(href!(rows::rows))
            hx-trigger="input changed delay:300ms from:input[name='q'], change from:select, submit"
            hx-target="#login-rows"
            hx-swap="innerHTML"
            hx-push-url="false"
        >
            <input type="hidden" name="who" value=(who)>
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Whole email or IP address"
                aria-label="Search sign-in tries"
                class="w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base shadow-sm sm:max-w-sm sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
            <select
                name="result"
                aria-label="Filter by result"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                for option in ResultFilter::ALL {
                    <option value=(option.as_str()) selected=(result == option)>(option.label())</option>
                }
            </select>
        </form>
        data_table(columns: &HEADERS, body_id: "login-rows",
            rows::login_rows(query: query)
        )
        <p class="mt-3 text-xs leading-5 text-slate-500">
            "Email addresses are not stored, only a hint and a fingerprint to search by. Tries are kept for " (keep_days.to_string()) " days. Staying signed in is not a sign-in."
        </p>
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_funnel_says_how_many_got_an_account() {
        let funnel = Funnel {
            started: 8,
            entered: 6,
            created: 2,
        };
        let (rows, note) = funnel_rows(funnel, 30);
        assert_eq!(rows[2], ("Got an account".to_owned(), 2));
        assert!(note.ends_with("last 30 days: 25% got one"));
        let (_, nobody) = funnel_rows(Funnel::default(), 7);
        assert!(nobody.ends_with("last 7 days"));
    }
}
