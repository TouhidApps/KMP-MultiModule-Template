//! `GET /audit-logs`: every admin action, newest first, filterable by action.

pub mod rows;

use app_core::pagination::PageRequest;
use app_domain::audit::{AuditAction, AuditFilter};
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

crate::auth::permission_layer!(app_domain::audit::permissions::VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "audit",
    nav: &[crate::modules::NavEntry {
        label: "Audit log",
        section: crate::modules::NavSection::Monitoring,
        permission: Some(app_domain::audit::permissions::VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On phones the admin's email moves under the action, and the target hides.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("When"),
    Column::secondary("Admin"),
    Column::main("Action"),
    Column::secondary("Target"),
];
const PAGE_SIZE: u32 = 30;

#[query_params(error = bad_request)]
#[derive(Serialize)]
pub struct AuditQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl AuditQuery {
    fn filter(&self) -> topcoat::Result<AuditFilter> {
        let action = self
            .action
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<AuditAction>)
            .transpose()
            .or_http()?;
        Ok(AuditFilter { action })
    }

    fn page(&self) -> topcoat::Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<AuditQuery>(cx)?;
    let selected = query.action.clone().unwrap_or_default();

    Ok(view! {
        page_header(title: "Audit log", subtitle: Some("Every admin action. Entries cannot be edited or deleted."))

        <form
            class="mb-4"
            hx-get=(href!(rows::rows))
            hx-trigger="change"
            hx-target="#audit-rows"
            hx-swap="innerHTML"
        >
            <select
                name="action"
                aria-label="Filter by action"
                class="w-full rounded-lg border-0 py-2.5 sm:py-2 pr-8 pl-3 text-base shadow-sm sm:w-auto sm:text-sm ring-1 ring-inset ring-slate-300 focus:ring-2 focus:ring-brand-600"
            >
                <option value="" selected=(selected.is_empty())>"All actions"</option>
                for action in AuditAction::ALL {
                    <option value=(action.as_str()) selected=(selected == action.as_str())>(action.label())</option>
                }
            </select>
        </form>

        data_table(columns: &HEADERS, body_id: "audit-rows",
            rows::audit_rows(query: query)
        )
    })
}
