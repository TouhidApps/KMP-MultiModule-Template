//! `GET /admin/backups`: the copies of the database, newest first, and how to
//! restore one. `POST /admin/backups/create` starts one now.
//! `backups/rows.rs` has the rows, `backups/backup_id.rs` the download.

pub mod backup_id;
pub mod rows;

use app_core::{error::AppError, pagination::PageRequest};
use app_domain::backups::{
    permissions::{MANAGE, VIEW},
    settings::KEEP_DAYS,
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page, query_params, response::Response, route},
    view::{View, view},
};

use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment, to_http},
    state::state,
    ui::{Column, Tone, alert, data_table, page_header, submit_button},
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "backups",
    nav: &[crate::modules::NavEntry {
        label: "Backups",
        section: crate::modules::NavSection::Administration,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On phones the size and time move under the date.
pub(crate) const HEADERS: [Column; 5] = [
    Column::main("Started"),
    Column::main("Result"),
    Column::secondary("Size"),
    Column::secondary("Took"),
    Column::main(""),
];
const PAGE_SIZE: u32 = 25;

#[query_params(error = bad_request)]
#[derive(Serialize, Clone, Default)]
pub struct BackupsQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl BackupsQuery {
    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<BackupsQuery>(cx)?;
    let keep_days = state(cx)
        .settings
        .snapshot()
        .await
        .or_http()?
        .int(&KEEP_DAYS);
    let can_start = can(cx, MANAGE);
    let is_local = state(cx).backups.is_local();
    let kept = format!(
        "Made every night at 02:30 UTC and kept for {keep_days} days. The newest is always kept."
    );

    Ok(view! {
        page_header(title: "Backups", subtitle: Some("Copies of the whole database. Uploaded files are not in them."))
        if is_local {
            <div class="mb-6">alert(message: "Backups are stored on this server. If its disk breaks, the database and the backups are lost together: use S3 storage, or copy them to another place.", tone: Tone::Warning)</div>
        }
        <div id="backups-notice" class="mb-4 empty:hidden" aria-live="polite"></div>
        <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
            <p class="text-sm text-slate-600">(kept.as_str())</p>
            if can_start {
                <form hx-post=(href!(create)) hx-target="#backups-notice">
                    submit_button(label: "Back up now")
                </form>
            }
        </div>
        data_table(columns: &HEADERS, body_id: "backup-rows",
            rows::backup_rows(query: query)
        )
        <section class="mt-8 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-5">
            <h2 class="text-base font-semibold">"Restoring"</h2>
            <p class="mt-2 text-sm leading-6 text-slate-600">"Only the Owner can download a backup: it holds everything, personal data and password hashes included. Restore it into a new, empty database, look at it, and then point DATABASE_URL at that one:"</p>
            <pre class="theme-fixed mt-3 overflow-x-auto rounded-lg bg-slate-900 p-3 text-xs leading-5 text-slate-100">"createdb app_restored\npg_restore --no-owner --exit-on-error --dbname=app_restored backup.dump"</pre>
        </section>
    })
}

/// Queues a backup. It shows in the list once a worker has started it.
#[route(POST "./create")]
pub async fn create(cx: &Cx) -> Result<Response> {
    let result = state(cx).backups.request(&signed_in(cx).actor()).await;
    let (message, tone) = match result {
        Ok(()) => (
            "The backup starts in a few seconds. Reload the page to see how it went.".to_owned(),
            Tone::Success,
        ),
        Err(AppError::Conflict(message)) => (message, Tone::Warning),
        Err(other) => return Err(to_http(other)),
    };
    fragment(cx, view! { alert(message: message.as_str(), tone: tone) }).await
}
