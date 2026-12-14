//! `GET /users`: the user directory with live search, a status filter and
//! infinite scroll. Searching swaps only the table rows (`users/rows`).

pub mod rows;
pub mod user_id;

use app_core::pagination::PageRequest;
use app_domain::users::{UserFilter, UserStatus};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params},
    view::{View, view},
};

use crate::{
    http::ResultExt,
    ui::{Column, data_table, page_header},
};

crate::auth::permission_layer!(app_domain::users::permissions::VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "users",
    nav: &[crate::modules::NavEntry {
        label: "App users",
        section: crate::modules::NavSection::People,
        permission: Some(app_domain::users::permissions::VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On phones the status moves under the user, and "Joined" hides.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("User"),
    Column::secondary("Status"),
    Column::secondary("Joined"),
    Column::main(""),
];
const PAGE_SIZE: u32 = 25;

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize)]
pub struct UsersQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl UsersQuery {
    fn filter(&self) -> topcoat::Result<UserFilter> {
        let status = self
            .status
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<UserStatus>)
            .transpose()
            .or_http()?;
        Ok(UserFilter::new(self.q.as_deref(), status))
    }

    fn page(&self) -> topcoat::Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<UsersQuery>(cx)?;
    let search = query.q.clone().unwrap_or_default();
    let selected = query.status.clone().unwrap_or_default();

    Ok(view! {
        page_header(title: "Users", subtitle: Some("People using the app."))

        <form
            class="mb-4 flex flex-wrap gap-3"
            role="search"
            hx-get=(href!(rows::rows))
            hx-trigger="input changed delay:300ms from:input[name='q'], change from:select, submit"
            hx-target="#user-rows"
            hx-swap="innerHTML"
            hx-push-url="false"
        >
            <input
                type="search"
                name="q"
                value=(search.as_str())
                placeholder="Search by email or name"
                aria-label="Search users"
                class="w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base shadow-sm sm:max-w-xs sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
            <select
                name="status"
                aria-label="Filter by status"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(selected.is_empty())>"All statuses"</option>
                for status in UserStatus::ALL {
                    <option value=(status.as_str()) selected=(selected == status.as_str())>(status.label())</option>
                }
            </select>
        </form>

        data_table(columns: &HEADERS, body_id: "user-rows",
            rows::user_rows(query: query)
        )
    })
}
