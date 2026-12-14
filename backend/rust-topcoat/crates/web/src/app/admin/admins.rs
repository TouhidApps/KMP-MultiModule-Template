//! `GET /admins`: admin accounts, newest first, with approve / disable /
//! enable actions. Registrations wait here as "Pending approval".

pub mod admin_id;
pub mod rows;

use app_core::pagination::PageRequest;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{page, query_params},
    view::{View, view},
};

use crate::{
    http::ResultExt,
    state::state,
    ui::{Column, Tone, alert, data_table, page_header},
};

crate::auth::permission_layer!(app_domain::admins::permissions::VIEW);

/// On phones the role and status move under the admin; "Joined" hides.
pub(crate) const HEADERS: [Column; 5] = [
    Column::main("Admin"),
    Column::secondary("Role"),
    Column::secondary("Status"),
    Column::secondary("Joined"),
    Column::main(""),
];
const PAGE_SIZE: u32 = 25;

#[query_params(error = bad_request)]
#[derive(Serialize)]
pub struct AdminsQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl AdminsQuery {
    fn page(&self) -> topcoat::Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<AdminsQuery>(cx)?;
    let pending = state(cx).admins.pending_count().await.or_http()?;
    let pending_message = match pending {
        0 => None,
        1 => Some("1 account is waiting for approval.".to_owned()),
        n => Some(format!("{n} accounts are waiting for approval.")),
    };

    Ok(view! {
        page_header(title: "Admins", subtitle: Some("People who can sign in to this panel."))
        if let Some(message) = &pending_message {
            <div class="mb-4">alert(message: message.as_str(), tone: Tone::Warning)</div>
        }
        data_table(columns: &HEADERS, body_id: "admin-rows",
            rows::admin_rows(query: query)
        )
    })
}
