//! `GET /admin/outgoing-calls?show=&provider=&q=`: the calls to other
//! services. First how each did in the last 24 hours, then single calls,
//! latest first. `q` also takes a request ID. `outgoing_calls/rows.rs` has
//! the rows.

pub mod rows;

use app_core::{error::AppResult, pagination::PageRequest};
use app_domain::outgoing_calls::{CallFilter, CallStats, Provider, permissions::VIEW};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params},
    view::{View, component, view},
};

use crate::{
    auth::signed_in,
    dashboard::{Card, DashboardPart, Group, Summary},
    http::ResultExt,
    state::state,
    ui::{
        Column, PHONE_ONLY, SECONDARY_CELL, StatusTab, data_table, number, page_header, pill_tabs,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "outgoing_calls",
    nav: &[crate::modules::NavEntry {
        label: "Outgoing calls",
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
    let stats = state(cx)
        .outgoing_calls
        .stats(&signed_in(cx).actor())
        .await?;
    let failed: u64 = stats.iter().map(|row| row.tally.failures).sum();
    let calls: u64 = stats.iter().map(|row| row.tally.calls).sum();
    let hint = format!("last 24 hours, of {}", number(calls));
    // Single failures are normal: networks fail, and push tokens expire.
    Ok(Card::new("Failed outgoing calls", number(failed), hint)
        .needs_look(failed * 10 >= calls.max(1))
        .into())
}

/// On phones the result, time and date move under the call.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Call"),
    Column::secondary("Result"),
    Column::secondary("Time"),
    Column::secondary("When"),
];
const STATS_HEADERS: [Column; 5] = [
    Column::main("Last 24 hours"),
    Column::secondary("Calls"),
    Column::secondary("Failed"),
    Column::secondary("Average"),
    Column::secondary("Slowest"),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct CallsQuery {
    /// `failed`: only failed calls; anything else: all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

const FAILED: &str = "failed";

impl CallsQuery {
    fn filter(&self) -> Result<CallFilter> {
        let provider = self
            .provider
            .as_deref()
            .map(str::trim)
            .filter(|provider| !provider.is_empty())
            .map(str::parse)
            .transpose()
            .or_http()?;
        let filter = CallFilter {
            provider,
            failed_only: self.show.as_deref() == Some(FAILED),
            ..CallFilter::default()
        };
        Ok(filter.searching(self.q.as_deref().unwrap_or_default()))
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// "All calls" and "Failed", keeping the other filters.
fn tabs(cx: &Cx, query: &CallsQuery, failed_only: bool) -> Vec<StatusTab> {
    [("All calls", None), ("Failed", Some(FAILED))]
        .into_iter()
        .map(|(label, show)| {
            let url = href!(index)
                .query(CallsQuery {
                    show: show.map(str::to_owned),
                    cursor: None,
                    ..query.clone()
                })
                .resolve(cx);
            (label.to_owned(), url, show.is_some() == failed_only)
        })
        .collect()
}

/// "240 ms", "1.4 s", with a space that does not break the line.
fn duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}\u{a0}ms")
    } else {
        format!("{}.{}\u{a0}s", ms / 1_000, ms % 1_000 / 100)
    }
}

/// "0", "3 (12%)", "1 (<1%)".
fn failures(stats: &CallStats) -> String {
    let (failed, calls) = (stats.tally.failures, stats.tally.calls);
    match (failed * 100).checked_div(calls) {
        None | Some(_) if failed == 0 => "0".to_owned(),
        None | Some(0) => format!("{failed} (<1%)"),
        Some(percent) => format!("{failed} ({percent}%)"),
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<CallsQuery>(cx)?;
    let filter = query.filter()?;
    let stats = state(cx)
        .outgoing_calls
        .stats(&signed_in(cx).actor())
        .await
        .or_http()?;
    let tabs = tabs(cx, query, filter.failed_only);
    let show = if filter.failed_only { FAILED } else { "" };
    let provider = filter.provider.map_or("", Provider::as_str);
    let search = query.q.clone().unwrap_or_default();

    Ok(view! {
        page_header(title: "Outgoing calls", subtitle: Some("What this server asks of other services, how long it takes and what fails."))
        <div class="mb-8">
            data_table(columns: &STATS_HEADERS, body_id: "outgoing-call-stats",
                stats_rows(stats: &stats)
            )
        </div>
        <div class="mb-4">pill_tabs(label: "Result", tabs: &tabs)</div>
        <form
            class="mb-4 flex flex-wrap gap-3"
            role="search"
            hx-get=(href!(rows::rows))
            hx-trigger="input changed delay:300ms from:input[name='q'], change from:select, submit"
            hx-target="#outgoing-call-rows"
            hx-swap="innerHTML"
            hx-push-url="false"
        >
            <input type="hidden" name="show" value=(show)>
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Search errors, or paste a request ID"
                aria-label="Search outgoing calls"
                class="w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base shadow-sm sm:max-w-sm sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
            <select
                name="provider"
                aria-label="Filter by service"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(provider.is_empty())>"All services"</option>
                for option in Provider::ALL {
                    <option value=(option.as_str()) selected=(provider == option.as_str())>(option.label())</option>
                }
            </select>
        </form>
        data_table(columns: &HEADERS, body_id: "outgoing-call-rows",
            rows::call_rows(query: query)
        )
        <p class="mt-3 text-xs text-slate-500">"Pushes that were sent and files that were read are counted above, but not listed one by one."</p>
    })
}

#[component]
async fn stats_rows(cx: &Cx, stats: &[CallStats]) -> Result<impl View> {
    Ok(view! {
        if stats.is_empty() {
            <tr>
                <td colspan="5" class="px-4 py-10 text-center text-sm text-slate-500">
                    "No calls in the last 24 hours."
                </td>
            </tr>
        }
        #[key(stats.operation.as_str())]
        for stats in stats {
            let failed = failures(stats);
            let average = duration(stats.tally.average_ms());
            let slowest = duration(stats.tally.slowest_ms);
            let failed_class = if stats.tally.failures > 0 { "font-medium text-rose-700" } else { "text-slate-600" };
            <tr>
                <td class="px-4 py-3">
                    <p class="font-medium text-slate-900">(stats.operation.provider().label())</p>
                    <p class="mt-0.5 text-xs text-slate-500">(stats.operation.label())</p>
                    <p class=(format!("mt-1.5 text-xs text-slate-500 {PHONE_ONLY}"))>
                        (stats.tally.calls.to_string()) (if stats.tally.calls == 1 { " call · " } else { " calls · " }) <span class=(failed_class)>(failed.as_str()) " failed"</span> " · average " (average.as_str()) " · slowest " (slowest.as_str())
                    </p>
                </td>
                <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(stats.tally.calls.to_string())</td>
                <td class=(format!("px-4 py-3 tabular-nums {failed_class} {SECONDARY_CELL}"))>(failed.as_str())</td>
                <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(average.as_str())</td>
                <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(slowest.as_str())</td>
            </tr>
        }
    })
}

#[cfg(test)]
mod tests {
    use app_domain::outgoing_calls::{CallTally, Operation};

    use super::*;

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!(duration(240), "240\u{a0}ms");
        assert_eq!(duration(1_430), "1.4\u{a0}s");
        for (failures_, calls, text) in [(0, 9, "0"), (3, 25, "3 (12%)"), (1, 1_251, "1 (<1%)")] {
            let stats = CallStats {
                operation: Operation::PushSend,
                tally: CallTally {
                    calls,
                    failures: failures_,
                    ..CallTally::default()
                },
            };
            assert_eq!(failures(&stats), text);
        }
    }
}
