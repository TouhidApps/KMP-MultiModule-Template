//! `GET /admin/backups/rows`: rows of backups, plus an infinite-scroll trigger
//! for the next page. Returned without a layout.

use app_domain::backups::{Backup, BackupState};
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{BackupsQuery, HEADERS, backup_id};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, TEXT_LINK, Tone, badge, date_time, file_size, load_more_row},
};

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<BackupsQuery>(cx)?;
    fragment(cx, view! { backup_rows(query: query) }).await
}

/// "48 s", "3 min 5 s".
fn took(from: DateTime<Utc>, to: DateTime<Utc>) -> String {
    let seconds = (to - from).num_seconds().max(0);
    match seconds / 60 {
        0 => format!("{seconds}\u{a0}s"),
        minutes => format!("{minutes}\u{a0}min {}\u{a0}s", seconds % 60),
    }
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn backup_rows(cx: &Cx, query: &BackupsQuery) -> Result<impl View> {
    let page = state(cx)
        .backups
        .list(&signed_in(cx).actor(), &query.page()?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        let next = BackupsQuery {
            cursor: Some(cursor),
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if page.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No backups yet."
                </td>
            </tr>
        }
        #[key(backup.id.as_u128())]
        for backup in &page.items {
            backup_row(backup: backup)
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

#[component]
async fn backup_row(cx: &Cx, backup: &Backup) -> Result<impl View> {
    let started = backup.started_at;
    let (label, tone, size, time, reason) = match &backup.state {
        BackupState::Running => ("Running", Tone::Info, "—".to_owned(), "—".to_owned(), None),
        BackupState::Done {
            finished_at,
            size_bytes,
        } => (
            "Done",
            Tone::Success,
            file_size(i64::try_from(*size_bytes).unwrap_or(i64::MAX)),
            took(started, *finished_at),
            None,
        ),
        BackupState::Failed {
            finished_at,
            reason,
        } => (
            "Failed",
            Tone::Danger,
            "—".to_owned(),
            took(started, *finished_at),
            Some(reason.as_str()),
        ),
    };
    let is_done = matches!(backup.state, BackupState::Done { .. });
    let download = (is_done && signed_in(cx).actor().is_owner())
        .then(|| href!(backup_id::download, backup_id: backup.id).resolve(cx));

    Ok(view! {
        <tr class="hover:bg-slate-50">
            <td class="px-4 py-3 text-sm">
                <p class="font-medium text-slate-900">(date_time(started))</p>
                if is_done {
                    <p class=(format!("mt-0.5 text-xs text-slate-500 {PHONE_ONLY}"))>(size.as_str()) " · " (time.as_str())</p>
                }
                if let Some(reason) = reason {
                    <p class="mt-1 text-xs break-words text-rose-700">(reason)</p>
                }
            </td>
            <td class="px-4 py-3">badge(label: label, tone: tone)</td>
            <td class=(format!("px-4 py-3 whitespace-nowrap tabular-nums text-slate-600 {SECONDARY_CELL}"))>(size.as_str())</td>
            <td class=(format!("px-4 py-3 whitespace-nowrap tabular-nums text-slate-600 {SECONDARY_CELL}"))>(time.as_str())</td>
            <td class="px-4 py-3 text-right text-sm">
                if let Some(url) = &download {
                    <a href=(url.as_str()) class=(TEXT_LINK)>"Download"</a>
                }
            </td>
        </tr>
    })
}
