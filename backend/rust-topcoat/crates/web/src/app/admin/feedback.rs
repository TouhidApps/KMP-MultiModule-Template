//! `GET /admin/feedback?status=&category=&q=`: what people wrote from the
//! app and the website, newest first, with status tabs and counts, a
//! category filter, live search and infinite scroll (`feedback/rows.rs`).
//! `feedback/feedback_id.rs` is one message.

pub mod feedback_id;
pub mod rows;

use app_core::{error::AppResult, pagination::PageRequest};
use app_domain::feedback::{FeedbackCategory, FeedbackFilter, FeedbackStatus, permissions::VIEW};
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
    ui::{Column, StatusTab, Tone, data_table, number, page_header, pill_tabs},
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "feedback",
    nav: &[crate::modules::NavEntry {
        label: "Feedback",
        section: crate::modules::NavSection::Support,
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

async fn summary(cx: &Cx) -> AppResult<Summary> {
    let counts = state(cx).feedback.counts(&signed_in(cx).actor()).await?;
    let count = |wanted| {
        counts
            .iter()
            .find(|(status, _)| *status == wanted)
            .map_or(0, |(_, count)| *count)
    };
    let (new, started) = (
        count(FeedbackStatus::New),
        count(FeedbackStatus::InProgress),
    );
    let hint = format!("{} new, {} in progress", number(new), number(started));
    Ok(Card::new("Open feedback", number(new + started), hint).into())
}

/// On phones the status, sender and date move under the message.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Message"),
    Column::secondary("Status"),
    Column::secondary("From"),
    Column::secondary("Sent"),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct FeedbackQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl FeedbackQuery {
    fn filter(&self) -> Result<FeedbackFilter> {
        let given = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Ok(FeedbackFilter {
            status: given(&self.status)
                .map(|status| status.parse())
                .transpose()
                .or_http()?,
            category: given(&self.category)
                .map(|category| category.parse())
                .transpose()
                .or_http()?,
            search: given(&self.q),
        })
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// The badge tone of a status.
#[must_use]
pub fn status_tone(status: FeedbackStatus) -> Tone {
    match status {
        FeedbackStatus::New => Tone::Info,
        FeedbackStatus::InProgress => Tone::Warning,
        FeedbackStatus::Resolved => Tone::Success,
        FeedbackStatus::Dismissed => Tone::Neutral,
    }
}

/// "All (12)", "New (3)", … keeping the other filters.
fn tabs(
    cx: &Cx,
    query: &FeedbackQuery,
    selected: Option<FeedbackStatus>,
    counts: &[(FeedbackStatus, u64)],
) -> Vec<StatusTab> {
    let total = counts.iter().map(|(_, count)| count).sum();
    std::iter::once((None, total))
        .chain(counts.iter().map(|(status, count)| (Some(*status), *count)))
        .map(|(status, count)| {
            let url = href!(index)
                .query(FeedbackQuery {
                    status: status.map(|status| status.as_str().to_owned()),
                    cursor: None,
                    ..query.clone()
                })
                .resolve(cx);
            let label = status.map_or("All", FeedbackStatus::label);
            (format!("{label} ({count})"), url, status == selected)
        })
        .collect()
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<FeedbackQuery>(cx)?;
    let filter = query.filter()?;
    let counts = state(cx)
        .feedback
        .counts(&signed_in(cx).actor())
        .await
        .or_http()?;
    let tabs = tabs(cx, query, filter.status, &counts);
    let status = filter.status.map_or("", FeedbackStatus::as_str);
    let category = filter.category.map_or("", FeedbackCategory::as_str);
    let search = filter.search.unwrap_or_default();

    Ok(view! {
        page_header(title: "Feedback", subtitle: Some("What people wrote to you from the app and the website."))
        <div class="mb-4">pill_tabs(label: "Status", tabs: &tabs)</div>
        <form
            class="mb-4 flex flex-wrap gap-3"
            role="search"
            hx-get=(href!(rows::rows))
            hx-trigger="input changed delay:300ms from:input[name='q'], change from:select, submit"
            hx-target="#feedback-rows"
            hx-swap="innerHTML"
            hx-push-url="false"
        >
            <input type="hidden" name="status" value=(status)>
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Search messages, emails, phones or notes"
                aria-label="Search feedback"
                class="w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base shadow-sm sm:max-w-sm sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
            <select
                name="category"
                aria-label="Filter by category"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(category.is_empty())>"All categories"</option>
                for option in FeedbackCategory::ALL {
                    <option value=(option.as_str()) selected=(category == option.as_str())>(option.label())</option>
                }
            </select>
        </form>
        data_table(columns: &HEADERS, body_id: "feedback-rows",
            rows::feedback_rows(query: query)
        )
    })
}
