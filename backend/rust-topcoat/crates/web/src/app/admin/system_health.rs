//! `GET /admin/system-health`: problems first, then the server, the database
//! and the job queue. `system_health/services.rs` tries email, Firebase and
//! file storage after the page has loaded, because that can take seconds.

pub mod services;

use app_core::error::AppResult;
use app_domain::{
    jobs::permissions::VIEW as VIEW_JOBS,
    system_health::{
        BackupHealth, DatabaseHealth, QueueHealth, SystemReport, TableSize, permissions::VIEW,
    },
};
use chrono::TimeDelta;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, component, view},
};

use crate::{
    app::admin::jobs as jobs_page,
    auth::{can, signed_in},
    dashboard::{Card, DashboardPart, Group, Summary},
    http::ResultExt,
    state::state,
    ui::{
        Column, PHONE_ONLY, SECONDARY_CELL, TEXT_LINK, Tone, alert, data_table, date_time,
        file_size, number, page_header, stat_card,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "system_health",
    nav: &[crate::modules::NavEntry {
        label: "System health",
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

/// The last backup only while backups are planned.
async fn summary(cx: &Cx) -> AppResult<Summary> {
    let report = state(cx)
        .system_health
        .report(&signed_in(cx).actor())
        .await?;
    let problems = report.problems();
    let value = match problems.len() {
        0 => "No problems".to_owned(),
        1 => "1 problem".to_owned(),
        count => format!("{count} problems"),
    };
    let hint = problems.first().map_or("database and jobs", String::as_str);
    let mut cards = vec![Card::new("Server", value, hint).needs_look(!problems.is_empty())];
    if report.backups.is_scheduled {
        let (value, hint) = report.backups.last_at.map_or_else(
            || ("None".to_owned(), "made every night".to_owned()),
            |at| {
                (
                    at.format("%-d %b").to_string(),
                    at.format("%H:%M UTC").to_string(),
                )
            },
        );
        cards.push(Card::new("Last backup", value, hint));
    }
    Ok(Summary { cards, chart: None })
}

const TABLE_HEADERS: [Column; 3] = [
    Column::main("Table"),
    Column::secondary("Rows (about)"),
    Column::main("Size"),
];
/// The others are summed up in one line.
const SHOWN_TABLES: usize = 15;

fn size(bytes: u64) -> String {
    file_size(i64::try_from(bytes).unwrap_or(i64::MAX))
}

/// "3 days 4 hours", "4 hours 12 minutes", "12 minutes".
fn how_long(time: TimeDelta) -> String {
    let part = |count: i64, word: &str| {
        let plural = if count == 1 { "" } else { "s" };
        format!("{count} {word}{plural}")
    };
    let (days, hours, minutes) = (
        time.num_days(),
        time.num_hours() % 24,
        time.num_minutes() % 60,
    );
    match (days, hours) {
        (1.., _) => format!("{} {}", part(days, "day"), part(hours, "hour")),
        (_, 1..) => format!("{} {}", part(hours, "hour"), part(minutes, "minute")),
        _ => part(minutes.max(0), "minute"),
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let report = state(cx)
        .system_health
        .report(&signed_in(cx).actor())
        .await
        .or_http()?;
    let problems = report.problems();
    let env = state(cx).env.to_string();

    Ok(view! {
        page_header(title: "System health", subtitle: Some("Whether this server and what it needs are working. Numbers are from the moment the page was opened."))
        <div class="mb-8 space-y-3">
            if problems.is_empty() {
                alert(message: "No problems found with the server, the database and the jobs.", tone: Tone::Success)
            }
            for problem in &problems {
                alert(message: problem.as_str(), tone: Tone::Warning)
            }
        </div>
        <h2 class="mb-3 text-base font-semibold">"Services"</h2>
        <div class="mb-8" id="services" hx-get=(href!(services::services)) hx-trigger="load" hx-swap="innerHTML" aria-live="polite">
            <p class="rounded-xl border border-slate-200 bg-white px-4 py-6 text-sm text-slate-500 shadow-sm">"Trying email, Firebase and file storage…"</p>
        </div>
        server_cards(report: &report, env: &env)
        queue_cards(queue: &report.queue)
        database_cards(database: &report.database, backups: &report.backups)
        database_tables(tables: &report.database.tables)
    })
}

#[component]
async fn server_cards(cx: &Cx, report: &SystemReport, env: &str) -> Result<impl View> {
    let server = report.server;
    let build = server.commit.map_or_else(
        || "commit unknown".to_owned(),
        |commit| format!("commit {}", commit.get(..7).unwrap_or(commit)),
    );
    let since = format!("since {}", date_time(server.started_at));
    let running = how_long(report.checked_at - server.started_at);
    let env = env.to_uppercase();
    Ok(view! {
        <h2 class="mb-3 text-base font-semibold">"Server"</h2>
        <div class="mb-8 grid grid-cols-1 gap-4 sm:grid-cols-3">
            stat_card(label: "Version", value: server.version, hint: Some(build.as_str()))
            stat_card(label: "Environment", value: env)
            stat_card(label: "Running for", value: running, hint: Some(since.as_str()))
        </div>
    })
}

#[component]
async fn queue_cards(cx: &Cx, queue: &QueueHealth) -> Result<impl View> {
    let jobs_url = can(cx, VIEW_JOBS).then(|| href!(jobs_page::index).resolve(cx));
    let oldest = queue
        .oldest_due_at
        .map(|due| format!("oldest from {}", date_time(due)));
    Ok(view! {
        <div class="mb-3 flex items-baseline justify-between gap-3">
            <h2 class="text-base font-semibold">"Background jobs"</h2>
            if let Some(url) = &jobs_url {
                <a href=(url.as_str()) class=(TEXT_LINK)>"All jobs"</a>
            }
        </div>
        <div class="mb-8 grid grid-cols-2 gap-4 lg:grid-cols-4">
            stat_card(label: "Waiting for a worker", value: number(queue.due), hint: oldest.as_deref())
            stat_card(label: "Running", value: number(queue.running))
            stat_card(label: "Planned for later", value: number(queue.later))
            stat_card(label: "Failed", value: number(queue.failed_today), hint: Some("last 24 hours"))
        </div>
    })
}

#[component]
async fn database_cards(
    cx: &Cx,
    database: &DatabaseHealth,
    backups: &BackupHealth,
) -> Result<impl View> {
    let last_backup = backups.last_at.map_or_else(
        || "None".to_owned(),
        |at| at.format("%-d %b %H:%M").to_string(),
    );
    let backup_hint = if backups.is_scheduled {
        "UTC, made every night"
    } else {
        "the schedule is paused"
    };
    let pool = database.pool;
    let version = format!("PostgreSQL {}", database.version);
    let migration = format!("last migration {}", database.migration);
    Ok(view! {
        <h2 class="mb-3 text-base font-semibold">"Database"</h2>
        <div class="mb-6 grid grid-cols-2 gap-4 lg:grid-cols-3">
            stat_card(label: "Size", value: size(database.size_bytes), hint: Some(version.as_str()))
            stat_card(label: "Answers in", value: format!("{}\u{a0}ms", database.answer_ms), hint: Some(migration.as_str()))
            stat_card(label: "Connections in use", value: format!("{} of {}", pool.in_use, pool.max), hint: Some("this server"))
            stat_card(label: "All connections", value: format!("{} of {}", database.connections, database.max_connections), hint: Some("database server"))
            stat_card(label: "Last backup", value: last_backup, hint: Some(backup_hint))
        </div>
    })
}

#[component]
async fn database_tables(cx: &Cx, tables: &[TableSize]) -> Result<impl View> {
    let (shown, others) = tables.split_at(tables.len().min(SHOWN_TABLES));
    let rest = size(others.iter().map(|table| table.bytes).sum());
    Ok(view! {
        data_table(columns: &TABLE_HEADERS, body_id: "table-sizes",
            for table in shown {
                let rows = number(table.rows);
                <tr>
                    <td class="px-4 py-3">
                        <p class="font-medium break-all text-slate-900">(table.name.as_str())</p>
                        <p class=(format!("mt-0.5 text-xs text-slate-500 {PHONE_ONLY}"))>"about " (rows.as_str()) " rows"</p>
                    </td>
                    <td class=(format!("px-4 py-3 tabular-nums text-slate-600 {SECONDARY_CELL}"))>(rows.as_str())</td>
                    <td class="px-4 py-3 whitespace-nowrap tabular-nums text-slate-600">(size(table.bytes))</td>
                </tr>
            }
        )
        <p class="mt-3 text-xs leading-5 text-slate-500">
            "Sizes include indexes."
            if !others.is_empty() {
                (format!(" {} smaller tables use {rest} together.", others.len()))
            }
        </p>
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_in_words() {
        for (minutes, text) in [
            (0, "0 minutes"),
            (1, "1 minute"),
            (61, "1 hour 1 minute"),
            (3 * 24 * 60 + 250, "3 days 4 hours"),
        ] {
            assert_eq!(how_long(TimeDelta::minutes(minutes)), text);
        }
    }
}
