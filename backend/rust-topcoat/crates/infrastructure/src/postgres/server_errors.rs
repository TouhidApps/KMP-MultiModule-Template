//! Server errors: groups, their hourly counts and their newest samples.

use std::collections::BTreeMap;

use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::{
    server_errors::{
        MAX_SAMPLES, ServerErrorFilter, ServerErrorGroup, ServerErrorReport, ServerErrorRepository,
        ServerErrorSample, ServerErrorSource, ServerErrorTotals,
    },
    shared::{ErrorStatus, hour_of},
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{db_error, like_pattern};

#[derive(Debug, Clone)]
pub struct PgServerErrorRepository {
    pool: PgPool,
}

impl PgServerErrorRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct GroupRow {
    id: Uuid,
    status: String,
    source: String,
    place: Option<String>,
    message: String,
    event: Option<String>,
    location: String,
    panic: bool,
    total: i64,
    recent: i64,
    first_seen_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    status_changed_at: Option<DateTime<Utc>>,
    status_changed_by: Option<String>,
}

impl GroupRow {
    fn into_group(self) -> AppResult<ServerErrorGroup> {
        Ok(ServerErrorGroup {
            id: self.id,
            status: self.status.parse()?,
            source: self.source.parse()?,
            place: self.place,
            message: self.message,
            event: self.event,
            location: self.location,
            panic: self.panic,
            total: self.total.unsigned_abs(),
            recent: self.recent.unsigned_abs(),
            first_seen_at: self.first_seen_at,
            last_seen_at: self.last_seen_at,
            status_changed_at: self.status_changed_at,
            status_changed_by: self.status_changed_by,
        })
    }
}

/// `$1` is where `recent` starts.
macro_rules! groups {
    ($rest:literal) => {
        concat!(
            "SELECT g.id, g.status, g.source, g.place, g.message, g.event, g.location, g.panic, \
             g.total, \
             (SELECT COALESCE(sum(c.count), 0)::bigint FROM server_error_counts c \
              WHERE c.group_id = g.id AND c.hour >= $1) AS recent, \
             g.first_seen_at, g.last_seen_at, g.status_changed_at, g.status_changed_by \
             FROM server_error_groups g ",
            $rest
        )
    };
}

#[derive(sqlx::FromRow)]
struct SampleRow {
    id: Uuid,
    occurred_at: DateTime<Utc>,
    request_id: Option<Uuid>,
    message: String,
    location: String,
    context: Option<String>,
    backtrace: Option<String>,
}

type Tx<'a> = Transaction<'a, Postgres>;

/// The report's group, locked; made when the error is new. `None` when
/// there are too many already.
async fn group_for(
    tx: &mut Tx<'_>,
    report: &ServerErrorReport,
    max_groups: u32,
) -> AppResult<Option<Uuid>> {
    const FIND: &str = "SELECT id FROM server_error_groups WHERE fingerprint = $1 FOR UPDATE";
    let fingerprint = report.fingerprint.as_slice();
    let found: Option<Uuid> = sqlx::query_scalar(FIND)
        .bind(fingerprint)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?;
    if found.is_some() {
        return Ok(found);
    }
    let made: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO server_error_groups (id, fingerprint, status, source, place, message, \
             event, location, panic, total, first_seen_at, last_seen_at) \
         SELECT $1, $2, 'open', $3, $4, $5, $6, $7, $8, 0, $9, $9 \
         WHERE (SELECT count(*) FROM server_error_groups) < $10 \
         ON CONFLICT (fingerprint) DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(fingerprint)
    .bind(report.source.as_str())
    .bind(&report.place)
    .bind(&report.message)
    .bind(&report.event)
    .bind(&report.location)
    .bind(report.panic)
    .bind(report.occurred_at)
    .bind(i64::from(max_groups))
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    if made.is_some() {
        return Ok(made);
    }
    // Another server made it at the same moment, or there are too many.
    sqlx::query_scalar(FIND)
        .bind(fingerprint)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)
}

/// Counts the reports; opens a resolved group when it happened again.
async fn count(
    tx: &mut Tx<'_>,
    id: Uuid,
    latest: &ServerErrorReport,
    reports: &[ServerErrorReport],
) -> AppResult<()> {
    sqlx::query(
        "UPDATE server_error_groups \
         SET status = 'open', status_changed_at = $2, status_changed_by = NULL \
         WHERE id = $1 AND status = 'resolved' AND status_changed_at < $2",
    )
    .bind(id)
    .bind(latest.occurred_at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query(
        "UPDATE server_error_groups \
         SET message = $2, event = $3, location = $4, panic = panic OR $5, total = total + $6, \
             last_seen_at = GREATEST(last_seen_at, $7) \
         WHERE id = $1",
    )
    .bind(id)
    .bind(&latest.message)
    .bind(&latest.event)
    .bind(&latest.location)
    .bind(latest.panic)
    .bind(i64::try_from(reports.len()).unwrap_or(i64::MAX))
    .bind(latest.occurred_at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut hours: BTreeMap<DateTime<Utc>, i64> = BTreeMap::new();
    for report in reports {
        *hours.entry(hour_of(report.occurred_at)).or_default() += 1;
    }
    for (hour, count) in hours {
        sqlx::query(
            "INSERT INTO server_error_counts (group_id, hour, count) VALUES ($1, $2, $3) \
             ON CONFLICT (group_id, hour) \
             DO UPDATE SET count = server_error_counts.count + EXCLUDED.count",
        )
        .bind(id)
        .bind(hour)
        .bind(count)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    }
    Ok(())
}

/// Keeps the newest reports and drops the oldest beyond [`MAX_SAMPLES`].
async fn keep_samples(tx: &mut Tx<'_>, id: Uuid, reports: &[ServerErrorReport]) -> AppResult<()> {
    for report in &reports[reports.len().saturating_sub(MAX_SAMPLES)..] {
        sqlx::query(
            "INSERT INTO server_error_samples (id, group_id, occurred_at, request_id, message, \
                 location, context, backtrace) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(report.occurred_at)
        .bind(report.request_id)
        .bind(&report.message)
        .bind(&report.location)
        .bind(&report.context)
        .bind(&report.backtrace)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    }
    sqlx::query(
        "DELETE FROM server_error_samples WHERE id IN ( \
             SELECT id FROM server_error_samples WHERE group_id = $1 \
             ORDER BY occurred_at DESC, id DESC OFFSET $2)",
    )
    .bind(id)
    .bind(i64::try_from(MAX_SAMPLES).unwrap_or(i64::MAX))
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

#[async_trait]
impl ServerErrorRepository for PgServerErrorRepository {
    async fn record(&self, reports: &[ServerErrorReport], max_groups: u32) -> AppResult<bool> {
        let Some(latest) = reports.last() else {
            return Ok(true);
        };
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let Some(id) = group_for(&mut tx, &reports[0], max_groups).await? else {
            return Ok(false);
        };
        count(&mut tx, id, latest, reports).await?;
        keep_samples(&mut tx, id, reports).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(true)
    }

    async fn list(
        &self,
        filter: &ServerErrorFilter,
        page: &PageRequest,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Page<ServerErrorGroup>> {
        let rows: Vec<GroupRow> = sqlx::query_as(groups!(
            "WHERE ($2::text IS NULL OR g.status = $2)
               AND ($3::text IS NULL OR g.source = $3)
               AND ($4::text IS NULL OR g.message ILIKE $4 OR g.event ILIKE $4
                    OR g.place ILIKE $4 OR g.location ILIKE $4)
               AND ($5::uuid IS NULL OR EXISTS (
                    SELECT 1 FROM server_error_samples s
                    WHERE s.group_id = g.id AND s.request_id = $5))
               AND ($6::timestamptz IS NULL OR (g.last_seen_at, g.id) < ($6, $7))
             ORDER BY g.last_seen_at DESC, g.id DESC
             LIMIT $8"
        ))
        .bind(recent_since)
        .bind(filter.status.map(ErrorStatus::as_str))
        .bind(filter.source.map(ServerErrorSource::as_str))
        .bind(filter.search.as_deref().map(like_pattern))
        .bind(filter.request_id)
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let items = rows
            .into_iter()
            .map(GroupRow::into_group)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(items, page))
    }

    async fn totals(&self, since: DateTime<Utc>) -> AppResult<ServerErrorTotals> {
        let (errors, new_groups, open, resolved, ignored): (i64, i64, i64, i64, i64) =
            sqlx::query_as(
                "SELECT (SELECT COALESCE(sum(count), 0)::bigint FROM server_error_counts \
                         WHERE hour >= $1), \
                        count(*) FILTER (WHERE first_seen_at >= $1), \
                        count(*) FILTER (WHERE status = 'open'), \
                        count(*) FILTER (WHERE status = 'resolved'), \
                        count(*) FILTER (WHERE status = 'ignored') \
                 FROM server_error_groups",
            )
            .bind(since)
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(ServerErrorTotals {
            errors: errors.unsigned_abs(),
            new_groups: new_groups.unsigned_abs(),
            by_status: [open, resolved, ignored].map(i64::unsigned_abs),
        })
    }

    async fn get(
        &self,
        id: Uuid,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Option<ServerErrorGroup>> {
        let row: Option<GroupRow> = sqlx::query_as(groups!("WHERE g.id = $2"))
            .bind(recent_since)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(GroupRow::into_group).transpose()
    }

    async fn days(&self, id: Uuid, since: DateTime<Utc>) -> AppResult<Vec<(NaiveDate, u64)>> {
        let rows: Vec<(NaiveDate, i64)> = sqlx::query_as(
            "SELECT (hour AT TIME ZONE 'UTC')::date AS day, sum(count)::bigint \
             FROM server_error_counts WHERE group_id = $1 AND hour >= $2 \
             GROUP BY day ORDER BY day",
        )
        .bind(id)
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(day, count)| (day, count.unsigned_abs()))
            .collect())
    }

    async fn samples(&self, id: Uuid) -> AppResult<Vec<ServerErrorSample>> {
        let rows: Vec<SampleRow> = sqlx::query_as(
            "SELECT id, occurred_at, request_id, message, location, context, backtrace \
             FROM server_error_samples WHERE group_id = $1 ORDER BY occurred_at DESC, id DESC",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|row| ServerErrorSample {
                id: row.id,
                occurred_at: row.occurred_at,
                request_id: row.request_id,
                message: row.message,
                location: row.location,
                context: row.context,
                backtrace: row.backtrace,
            })
            .collect())
    }

    async fn set_status(
        &self,
        id: Uuid,
        status: ErrorStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool> {
        let changed = sqlx::query(
            "UPDATE server_error_groups \
             SET status = $2, status_changed_at = $3, status_changed_by = $4 WHERE id = $1",
        )
        .bind(id)
        .bind(status.as_str())
        .bind(at)
        .bind(by)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(changed.rows_affected() > 0)
    }

    async fn delete(&self, id: Uuid) -> AppResult<bool> {
        let deleted = sqlx::query("DELETE FROM server_error_groups WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(deleted.rows_affected() > 0)
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let groups = sqlx::query("DELETE FROM server_error_groups WHERE last_seen_at < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        sqlx::query("DELETE FROM server_error_counts WHERE hour < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(groups.rows_affected())
    }
}
