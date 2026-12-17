//! `GET /admin/devices`: app installs with live search, a platform filter, a
//! test devices filter and infinite scroll. Searching swaps only the table
//! rows (`devices/rows`). Test devices get test sends of pushes: UAT and
//! debug builds say so themselves, and admins mark other phones here.

pub mod rows;

use app_core::{error::AppResult, pagination::PageRequest};
use app_domain::{
    app_status::Platform,
    devices::{ACTIVE_DAYS, DeviceFilter},
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params},
    view::{View, view},
};

use crate::{
    dashboard::{Card, DashboardPart, Group, Summary},
    http::ResultExt,
    state::state,
    ui::{Column, data_table, number, page_header},
};

crate::auth::permission_layer!(app_domain::devices::permissions::VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "devices",
    nav: &[crate::modules::NavEntry {
        label: "Devices",
        section: crate::modules::NavSection::People,
        permission: Some(app_domain::devices::permissions::VIEW),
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
    let stats = state(cx).devices.stats().await?;
    let hint = format!("{} seen in {ACTIVE_DAYS} days", number(stats.active));
    Ok(Card::new("Devices", number(stats.total), hint).into())
}

/// On phones the app version and "Last seen" move under the device.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Device"),
    Column::secondary("App"),
    Column::secondary("User"),
    Column::secondary("Last seen"),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize)]
pub struct DevicesQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// `"1"`: test devices only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl DevicesQuery {
    fn filter(&self) -> topcoat::Result<DeviceFilter> {
        let platform = self
            .platform
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<Platform>)
            .transpose()
            .or_http()?;
        Ok(DeviceFilter {
            test_only: self.test.as_deref() == Some("1"),
            ..DeviceFilter::new(self.q.as_deref(), platform)
        })
    }

    fn page(&self) -> topcoat::Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<DevicesQuery>(cx)?;
    let search = query.q.clone().unwrap_or_default();
    let selected = query.platform.clone().unwrap_or_default();
    let test_only = query.test.as_deref() == Some("1");
    let stats = state(cx).devices.stats().await.or_http()?;
    let mut parts = vec![
        format!("{} installs", stats.total),
        format!("{} seen in {ACTIVE_DAYS} days", stats.active),
        format!("{} can get pushes", stats.with_push),
        format!("{} test devices", stats.test),
    ];
    parts.extend(
        stats
            .by_platform
            .iter()
            .map(|(platform, count)| format!("{} {count}", platform.label())),
    );
    let subtitle = parts.join(" · ");

    Ok(view! {
        page_header(title: "Devices", subtitle: Some(subtitle.as_str()))

        <form
            class="mb-4 flex flex-wrap gap-3"
            role="search"
            hx-get=(href!(rows::rows))
            hx-trigger="input changed delay:300ms from:input[name='q'], change from:select, change from:input[name='test'], submit"
            hx-target="#device-rows"
            hx-swap="innerHTML"
            hx-push-url="false"
        >
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Search by user email, model or version"
                aria-label="Search devices"
                class="w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base shadow-sm sm:max-w-xs sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
            <select
                name="platform"
                aria-label="Filter by platform"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(selected.is_empty())>"All platforms"</option>
                for platform in Platform::ALL {
                    <option value=(platform.as_str()) selected=(selected == platform.as_str())>(platform.label())</option>
                }
            </select>
            <label class="flex items-center gap-2 text-sm text-slate-700">
                <input type="checkbox" name="test" value="1" checked=(test_only) class="rounded text-brand-600 focus:ring-brand-600">
                "Test devices only"
            </label>
        </form>

        data_table(columns: &HEADERS, body_id: "device-rows",
            rows::device_rows(query: query)
        )
    })
}
