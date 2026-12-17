//! `GET /admin/server-errors?status=&source=&q=`: what goes wrong in this
//! server, one line per error, latest first. `q` also takes a request ID.
//! `server_errors/rows.rs` has the rows, `server_errors/error_id.rs` one error.

pub mod error_id;
pub mod rows;

use app_core::{error::AppResult, pagination::PageRequest};
use app_domain::{
    server_errors::{ServerErrorFilter, ServerErrorSource, permissions::VIEW},
    shared::ErrorStatus,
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
    ui::{Column, StatusTab, data_table, number, page_header, pill_tabs, stat_card},
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "server_errors",
    nav: &[crate::modules::NavEntry {
        label: "Server errors",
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
    let totals = state(cx)
        .server_errors
        .totals(&signed_in(cx).actor())
        .await?;
    let hint = format!("last 24 hours, {} new", number(totals.new_groups));
    Ok(Card::new("Server errors", number(totals.errors), hint)
        .needs_look(totals.new_groups > 0)
        .into())
}

/// On phones the counts and dates move under the error.
pub(crate) const HEADERS: [Column; 5] = [
    Column::main("Error"),
    Column::secondary("Status"),
    Column::secondary("Last 24 h"),
    Column::secondary("Total"),
    Column::secondary("Last seen"),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct ErrorsQuery {
    /// Empty or missing: open; `all`: every status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// The `status` value for every status.
const ALL: &str = "all";

impl ErrorsQuery {
    fn filter(&self) -> Result<ServerErrorFilter> {
        let given = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let filter = ServerErrorFilter {
            status: match given(&self.status).as_deref() {
                None => Some(ErrorStatus::Open),
                Some(ALL) => None,
                Some(status) => Some(status.parse().or_http()?),
            },
            source: given(&self.source)
                .map(|source| source.parse())
                .transpose()
                .or_http()?,
            ..ServerErrorFilter::default()
        };
        Ok(filter.searching(self.q.as_deref().unwrap_or_default()))
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// "Open (3)", "Resolved (1)", …, "All (5)", keeping the other filters.
fn tabs(
    cx: &Cx,
    query: &ErrorsQuery,
    selected: Option<ErrorStatus>,
    counts: [u64; 3],
) -> Vec<StatusTab> {
    ErrorStatus::ALL
        .into_iter()
        .map(Some)
        .zip(counts)
        .chain([(None, counts.iter().sum())])
        .map(|(status, count)| {
            let url = href!(index)
                .query(ErrorsQuery {
                    status: Some(status.map_or(ALL, ErrorStatus::as_str).to_owned()),
                    cursor: None,
                    ..query.clone()
                })
                .resolve(cx);
            let label = status.map_or("All", ErrorStatus::label);
            (format!("{label} ({count})"), url, status == selected)
        })
        .collect()
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<ErrorsQuery>(cx)?;
    let filter = query.filter()?;
    let app = state(cx);
    let totals = app
        .server_errors
        .totals(&signed_in(cx).actor())
        .await
        .or_http()?;
    let tabs = tabs(cx, query, filter.status, totals.by_status);
    let status = filter.status.map_or(ALL, ErrorStatus::as_str);
    let source = filter.source.map_or("", ServerErrorSource::as_str);
    let search = query.q.clone().unwrap_or_default();

    Ok(view! {
        page_header(title: "Server errors", subtitle: Some("What went wrong in this server. The same error is one line."))
        <div class="mb-6 grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4">
            stat_card(label: "Errors, last 24 hours", value: totals.errors.to_string())
            stat_card(label: "New, last 24 hours", value: totals.new_groups.to_string(), hint: Some("Seen for the first time."))
        </div>
        <div class="mb-4">pill_tabs(label: "Status", tabs: &tabs)</div>
        <form
            class="mb-4 flex flex-wrap gap-3"
            role="search"
            hx-get=(href!(rows::rows))
            hx-trigger="input changed delay:300ms from:input[name='q'], change from:select, submit"
            hx-target="#server-error-rows"
            hx-swap="innerHTML"
            hx-push-url="false"
        >
            <input type="hidden" name="status" value=(status)>
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Search, or paste a request ID"
                aria-label="Search server errors"
                class="w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base shadow-sm sm:max-w-sm sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
            <select
                name="source"
                aria-label="Filter by source"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(source.is_empty())>"All sources"</option>
                for option in ServerErrorSource::ALL {
                    <option value=(option.as_str()) selected=(source == option.as_str())>(option.label())</option>
                }
            </select>
        </form>
        data_table(columns: &HEADERS, body_id: "server-error-rows",
            rows::error_rows(query: query)
        )
    })
}
