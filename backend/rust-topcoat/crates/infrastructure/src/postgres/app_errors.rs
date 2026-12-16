//! App errors: groups, their hourly counts and their newest samples.

use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use app_domain::{
    app_errors::{
        AppErrorRepository, ErrorCount, ErrorFilter, ErrorGroup, ErrorReport, ErrorSample,
        ErrorStatus, ErrorTotals, MAX_SAMPLES, SpikeQuery, hour_of,
    },
    app_status::Platform,
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{db_error, like_pattern, to_i32, to_u32};

#[derive(Debug, Clone)]
pub struct PgAppErrorRepository {
    pool: PgPool,
}

impl PgAppErrorRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct GroupRow {
    id: Uuid,
    status: String,
    exception_class: Option<String>,
    tag: Option<String>,
    message: String,
    fatal: bool,
    total: i64,
    recent: i64,
    platforms: Vec<String>,
    first_seen_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    status_changed_at: Option<DateTime<Utc>>,
    status_changed_by: Option<String>,
}

impl GroupRow {
    fn into_group(self) -> AppResult<ErrorGroup> {
        Ok(ErrorGroup {
            id: self.id,
            status: self.status.parse()?,
            exception_class: self.exception_class,
            tag: self.tag,
            message: self.message,
            fatal: self.fatal,
            total: self.total.unsigned_abs(),
            recent: self.recent.unsigned_abs(),
            platforms: self
                .platforms
                .iter()
                .map(|platform| platform.parse())
                .collect::<AppResult<_>>()?,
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
            "SELECT g.id, g.status, g.exception_class, g.tag, g.message, g.fatal, g.total, \
             (SELECT COALESCE(sum(c.count), 0)::bigint FROM app_error_counts c \
              WHERE c.group_id = g.id AND c.hour >= $1) AS recent, \
             ARRAY(SELECT DISTINCT c.platform FROM app_error_counts c \
                   WHERE c.group_id = g.id ORDER BY c.platform) AS platforms, \
             g.first_seen_at, g.last_seen_at, g.status_changed_at, g.status_changed_by \
             FROM app_error_groups g ",
            $rest
        )
    };
}

#[derive(sqlx::FromRow)]
struct SampleRow {
    id: Uuid,
    received_at: DateTime<Utc>,
    occurred_at: DateTime<Utc>,
    platform: String,
    app_version: String,
    build: Option<i32>,
    os_version: Option<String>,
    model: Option<String>,
    screen: Option<String>,
    fatal: bool,
    message: String,
    stack_trace: Option<String>,
    fingerprint: Vec<u8>,
    exception_class: Option<String>,
    tag: Option<String>,
}

impl SampleRow {
    fn into_sample(self) -> AppResult<ErrorSample> {
        Ok(ErrorSample {
            id: self.id,
            received_at: self.received_at,
            report: ErrorReport {
                fingerprint: self
                    .fingerprint
                    .try_into()
                    .map_err(|_| AppError::internal("a fingerprint is not 32 bytes"))?,
                platform: self.platform.parse()?,
                app_version: self.app_version,
                build: self.build.map(|build| to_u32(build, "build")).transpose()?,
                os_version: self.os_version,
                model: self.model,
                occurred_at: self.occurred_at,
                fatal: self.fatal,
                tag: self.tag,
                message: self.message,
                exception_class: self.exception_class,
                stack_trace: self.stack_trace,
                screen: self.screen,
            },
        })
    }
}

type Tx<'a> = Transaction<'a, Postgres>;

/// The report's group, locked; made when the error is new. `None` when
/// there are too many already.
async fn group_for(
    tx: &mut Tx<'_>,
    report: &ErrorReport,
    at: DateTime<Utc>,
    max_groups: u32,
) -> AppResult<Option<Uuid>> {
    const FIND: &str = "SELECT id FROM app_error_groups WHERE fingerprint = $1 FOR UPDATE";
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
        "INSERT INTO app_error_groups (id, fingerprint, status, exception_class, tag, message, \
             fatal, total, first_seen_at, last_seen_at) \
         SELECT $1, $2, 'open', $3, $4, $5, $6, 0, $7, $7 \
         WHERE (SELECT count(*) FROM app_error_groups) < $8 \
         ON CONFLICT (fingerprint) DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(fingerprint)
    .bind(&report.exception_class)
    .bind(&report.tag)
    .bind(&report.message)
    .bind(report.fatal)
    .bind(at)
    .bind(i64::from(max_groups))
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    if made.is_some() {
        return Ok(made);
    }
    // Another request made it at the same moment, or there are too many.
    sqlx::query_scalar(FIND)
        .bind(fingerprint)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)
}

/// Counts the report; opens a resolved group when this platform and version
/// did not have the error before it was resolved.
async fn count(
    tx: &mut Tx<'_>,
    id: Uuid,
    report: &ErrorReport,
    at: DateTime<Utc>,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE app_error_groups g \
         SET status = 'open', status_changed_at = $2, status_changed_by = NULL \
         WHERE g.id = $1 AND g.status = 'resolved' \
           AND NOT EXISTS (SELECT 1 FROM app_error_counts c \
                           WHERE c.group_id = g.id AND c.platform = $3 AND c.app_version = $4 \
                             AND c.hour <= g.status_changed_at)",
    )
    .bind(id)
    .bind(at)
    .bind(report.platform.as_str())
    .bind(&report.app_version)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query(
        "UPDATE app_error_groups \
         SET message = $2, fatal = fatal OR $3, total = total + 1, \
             last_seen_at = GREATEST(last_seen_at, $4) \
         WHERE id = $1",
    )
    .bind(id)
    .bind(&report.message)
    .bind(report.fatal)
    .bind(at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query(
        "INSERT INTO app_error_counts (group_id, hour, platform, app_version, count) \
         VALUES ($1, $2, $3, $4, 1) \
         ON CONFLICT (group_id, hour, platform, app_version) \
         DO UPDATE SET count = app_error_counts.count + 1",
    )
    .bind(id)
    .bind(hour_of(at))
    .bind(report.platform.as_str())
    .bind(&report.app_version)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

/// Keeps the report and drops the oldest beyond [`MAX_SAMPLES`].
async fn keep_sample(
    tx: &mut Tx<'_>,
    id: Uuid,
    report: &ErrorReport,
    at: DateTime<Utc>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO app_error_samples (id, group_id, received_at, occurred_at, platform, \
             app_version, build, os_version, model, screen, fatal, message, stack_trace) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(at)
    .bind(report.occurred_at)
    .bind(report.platform.as_str())
    .bind(&report.app_version)
    .bind(
        report
            .build
            .map(|build| to_i32(build, "build"))
            .transpose()?,
    )
    .bind(&report.os_version)
    .bind(&report.model)
    .bind(&report.screen)
    .bind(report.fatal)
    .bind(&report.message)
    .bind(&report.stack_trace)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query(
        "DELETE FROM app_error_samples WHERE id IN ( \
             SELECT id FROM app_error_samples WHERE group_id = $1 \
             ORDER BY received_at DESC, id DESC OFFSET $2)",
    )
    .bind(id)
    .bind(i64::try_from(MAX_SAMPLES).unwrap_or(i64::MAX))
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

#[async_trait]
impl AppErrorRepository for PgAppErrorRepository {
    async fn record(
        &self,
        report: &ErrorReport,
        at: DateTime<Utc>,
        max_groups: u32,
    ) -> AppResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let Some(id) = group_for(&mut tx, report, at, max_groups).await? else {
            return Ok(false);
        };
        count(&mut tx, id, report, at).await?;
        keep_sample(&mut tx, id, report, at).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(true)
    }

    async fn list(
        &self,
        filter: &ErrorFilter,
        page: &PageRequest,
        recent_since: DateTime<Utc>,
    ) -> AppResult<Page<ErrorGroup>> {
        let rows: Vec<GroupRow> = sqlx::query_as(groups!(
            "WHERE ($2::text IS NULL OR g.status = $2)
               AND ($3::text IS NULL OR EXISTS (
                    SELECT 1 FROM app_error_counts c
                    WHERE c.group_id = g.id AND c.platform = $3))
               AND ($4::text IS NULL OR g.message ILIKE $4 OR g.exception_class ILIKE $4
                    OR g.tag ILIKE $4 OR EXISTS (
                    SELECT 1 FROM app_error_counts c
                    WHERE c.group_id = g.id AND c.app_version ILIKE $4))
               AND ($5::timestamptz IS NULL OR (g.last_seen_at, g.id) < ($5, $6))
             ORDER BY g.last_seen_at DESC, g.id DESC
             LIMIT $7"
        ))
        .bind(recent_since)
        .bind(filter.status.map(ErrorStatus::as_str))
        .bind(filter.platform.map(Platform::as_str))
        .bind(filter.search.as_deref().map(like_pattern))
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

    async fn totals(&self, since: DateTime<Utc>) -> AppResult<ErrorTotals> {
        let (errors, new_groups, open, resolved, ignored): (i64, i64, i64, i64, i64) =
            sqlx::query_as(
                "SELECT (SELECT COALESCE(sum(count), 0)::bigint FROM app_error_counts \
                         WHERE hour >= $1), \
                        count(*) FILTER (WHERE first_seen_at >= $1), \
                        count(*) FILTER (WHERE status = 'open'), \
                        count(*) FILTER (WHERE status = 'resolved'), \
                        count(*) FILTER (WHERE status = 'ignored') \
                 FROM app_error_groups",
            )
            .bind(since)
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(ErrorTotals {
            errors: errors.unsigned_abs(),
            new_groups: new_groups.unsigned_abs(),
            by_status: [open, resolved, ignored].map(i64::unsigned_abs),
        })
    }

    async fn get(&self, id: Uuid, recent_since: DateTime<Utc>) -> AppResult<Option<ErrorGroup>> {
        let row: Option<GroupRow> = sqlx::query_as(groups!("WHERE g.id = $2"))
            .bind(recent_since)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?;
        row.map(GroupRow::into_group).transpose()
    }

    async fn counts(&self, id: Uuid, since: DateTime<Utc>) -> AppResult<Vec<ErrorCount>> {
        let rows: Vec<(NaiveDate, String, String, i64)> = sqlx::query_as(
            "SELECT (hour AT TIME ZONE 'UTC')::date AS day, platform, app_version, \
                    sum(count)::bigint \
             FROM app_error_counts WHERE group_id = $1 AND hour >= $2 \
             GROUP BY day, platform, app_version ORDER BY day, platform, app_version",
        )
        .bind(id)
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(day, platform, app_version, count)| {
                Ok(ErrorCount {
                    day,
                    platform: platform.parse()?,
                    app_version,
                    count: count.unsigned_abs(),
                })
            })
            .collect()
    }

    async fn samples(&self, id: Uuid) -> AppResult<Vec<ErrorSample>> {
        let rows: Vec<SampleRow> = sqlx::query_as(
            "SELECT s.id, s.received_at, s.occurred_at, s.platform, s.app_version, s.build, \
                    s.os_version, s.model, s.screen, s.fatal, s.message, s.stack_trace, \
                    g.fingerprint, g.exception_class, g.tag \
             FROM app_error_samples s JOIN app_error_groups g ON g.id = s.group_id \
             WHERE s.group_id = $1 ORDER BY s.received_at DESC, s.id DESC",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(SampleRow::into_sample).collect()
    }

    async fn set_status(
        &self,
        id: Uuid,
        status: ErrorStatus,
        at: DateTime<Utc>,
        by: &str,
    ) -> AppResult<bool> {
        let changed = sqlx::query(
            "UPDATE app_error_groups \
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
        let deleted = sqlx::query("DELETE FROM app_error_groups WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(deleted.rows_affected() > 0)
    }

    async fn spiking(&self, query: &SpikeQuery) -> AppResult<Vec<(ErrorGroup, u64)>> {
        let hours = (query.since - query.usual_since).num_hours();
        let worst: Vec<(Uuid, i64)> = sqlx::query_as(
            "SELECT w.group_id, w.worst FROM ( \
                 SELECT group_id, max(in_hour)::bigint AS worst FROM ( \
                     SELECT group_id, hour, sum(count) AS in_hour FROM app_error_counts \
                     WHERE hour >= $1 GROUP BY group_id, hour) h \
                 GROUP BY group_id HAVING max(in_hour) >= $3) w \
             JOIN app_error_groups g ON g.id = w.group_id \
             WHERE g.status = 'open' AND (g.alerted_at IS NULL OR g.alerted_at < $4) \
               AND w.worst * $5 >= $6 * ( \
                   SELECT COALESCE(sum(c.count), 0) FROM app_error_counts c \
                   WHERE c.group_id = g.id AND c.hour >= $2 AND c.hour < $1) \
             ORDER BY w.worst DESC, w.group_id LIMIT $7",
        )
        .bind(query.since)
        .bind(query.usual_since)
        .bind(i64::from(query.threshold))
        .bind(query.alerted_before)
        .bind(hours)
        .bind(i64::from(query.factor))
        .bind(i64::from(query.limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let mut found = Vec::with_capacity(worst.len());
        for (id, count) in worst {
            if let Some(group) = self.get(id, query.since).await? {
                found.push((group, count.unsigned_abs()));
            }
        }
        Ok(found)
    }

    async fn mark_alerted(&self, ids: &[Uuid], at: DateTime<Utc>) -> AppResult<()> {
        sqlx::query("UPDATE app_error_groups SET alerted_at = $2 WHERE id = ANY($1)")
            .bind(ids)
            .bind(at)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(())
    }

    async fn top(&self, since: DateTime<Utc>, limit: u32) -> AppResult<Vec<ErrorGroup>> {
        let rows: Vec<GroupRow> = sqlx::query_as(groups!(
            "WHERE g.status <> 'ignored' AND EXISTS (
                 SELECT 1 FROM app_error_counts c WHERE c.group_id = g.id AND c.hour >= $1)
             ORDER BY recent DESC, g.id LIMIT $2"
        ))
        .bind(since)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(GroupRow::into_group).collect()
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let groups = sqlx::query("DELETE FROM app_error_groups WHERE last_seen_at < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        sqlx::query("DELETE FROM app_error_counts WHERE hour < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(groups.rows_affected())
    }
}
