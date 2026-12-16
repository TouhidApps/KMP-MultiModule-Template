//! Outgoing calls: hourly counts and single calls.

use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::outgoing_calls::{
    CallBatch, CallFilter, CallStats, CallTally, Operation, OutgoingCall, OutgoingCallRepository,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{db_error, like_pattern};

#[derive(Debug, Clone)]
pub struct PgOutgoingCallRepository {
    pool: PgPool,
}

impl PgOutgoingCallRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct CallRow {
    id: Uuid,
    operation: String,
    started_at: DateTime<Utc>,
    duration_ms: i64,
    status: Option<i32>,
    error: Option<String>,
    place: Option<String>,
    request_id: Option<Uuid>,
}

impl CallRow {
    fn into_call(self) -> AppResult<OutgoingCall> {
        Ok(OutgoingCall {
            id: self.id,
            operation: self.operation.parse()?,
            started_at: self.started_at,
            duration_ms: self.duration_ms.unsigned_abs(),
            status: self.status.and_then(|status| u16::try_from(status).ok()),
            error: self.error,
            place: self.place,
            request_id: self.request_id,
        })
    }
}

#[derive(sqlx::FromRow)]
struct StatsRow {
    operation: String,
    calls: i64,
    failures: i64,
    total_ms: i64,
    slowest_ms: i64,
}

fn big(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// All calls in one statement.
async fn insert(tx: &mut Transaction<'_, Postgres>, calls: &[OutgoingCall]) -> AppResult<()> {
    fn column<T>(calls: &[OutgoingCall], value: impl Fn(&OutgoingCall) -> T) -> Vec<T> {
        calls.iter().map(value).collect()
    }
    sqlx::query(
        "INSERT INTO outgoing_calls \
             (id, operation, started_at, duration_ms, status, error, place, request_id) \
         SELECT * FROM UNNEST($1::uuid[], $2::text[], $3::timestamptz[], $4::bigint[], \
             $5::integer[], $6::text[], $7::text[], $8::uuid[])",
    )
    .bind(column(calls, |call| call.id))
    .bind(column(calls, |call| call.operation.as_str()))
    .bind(column(calls, |call| call.started_at))
    .bind(column(calls, |call| big(call.duration_ms)))
    .bind(column(calls, |call| call.status.map(i32::from)))
    .bind(column(calls, |call| call.error.clone()))
    .bind(column(calls, |call| call.place.clone()))
    .bind(column(calls, |call| call.request_id))
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

#[async_trait]
impl OutgoingCallRepository for PgOutgoingCallRepository {
    async fn save(&self, batch: &CallBatch) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        for ((hour, operation), tally) in &batch.tallies {
            sqlx::query(
                "INSERT INTO outgoing_call_counts AS c \
                     (hour, operation, calls, failures, total_ms, slowest_ms) \
                 VALUES ($1, $2, $3, $4, $5, $6) \
                 ON CONFLICT (hour, operation) DO UPDATE SET \
                     calls = c.calls + EXCLUDED.calls, \
                     failures = c.failures + EXCLUDED.failures, \
                     total_ms = c.total_ms + EXCLUDED.total_ms, \
                     slowest_ms = GREATEST(c.slowest_ms, EXCLUDED.slowest_ms)",
            )
            .bind(hour)
            .bind(operation.as_str())
            .bind(big(tally.calls))
            .bind(big(tally.failures))
            .bind(big(tally.total_ms))
            .bind(big(tally.slowest_ms))
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        if !batch.calls.is_empty() {
            insert(&mut tx, &batch.calls).await?;
        }
        tx.commit().await.map_err(db_error)
    }

    async fn list(&self, filter: &CallFilter, page: &PageRequest) -> AppResult<Page<OutgoingCall>> {
        let operations: Option<Vec<&str>> = filter
            .provider
            .map(|provider| provider.operations().map(Operation::as_str).collect());
        let rows: Vec<CallRow> = sqlx::query_as(
            "SELECT id, operation, started_at, duration_ms, status, error, place, request_id \
             FROM outgoing_calls \
             WHERE ($1::text[] IS NULL OR operation = ANY($1)) \
               AND (NOT $2 OR error IS NOT NULL) \
               AND ($3::text IS NULL OR error ILIKE $3 OR place ILIKE $3) \
               AND ($4::uuid IS NULL OR request_id = $4) \
               AND ($5::timestamptz IS NULL OR (started_at, id) < ($5, $6)) \
             ORDER BY started_at DESC, id DESC \
             LIMIT $7",
        )
        .bind(operations)
        .bind(filter.failed_only)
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
            .map(CallRow::into_call)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(items, page))
    }

    async fn stats(&self, since: DateTime<Utc>) -> AppResult<Vec<CallStats>> {
        let rows: Vec<StatsRow> = sqlx::query_as(
            "SELECT operation, sum(calls)::bigint AS calls, sum(failures)::bigint AS failures, \
                    sum(total_ms)::bigint AS total_ms, max(slowest_ms) AS slowest_ms \
             FROM outgoing_call_counts WHERE hour >= $1 GROUP BY operation",
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let mut stats = rows
            .into_iter()
            .map(|row| {
                Ok(CallStats {
                    operation: row.operation.parse()?,
                    tally: CallTally {
                        calls: row.calls.unsigned_abs(),
                        failures: row.failures.unsigned_abs(),
                        total_ms: row.total_ms.unsigned_abs(),
                        slowest_ms: row.slowest_ms.unsigned_abs(),
                    },
                })
            })
            .collect::<AppResult<Vec<_>>>()?;
        stats.sort_by_key(|stats| stats.operation);
        Ok(stats)
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let calls = sqlx::query("DELETE FROM outgoing_calls WHERE started_at < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        sqlx::query("DELETE FROM outgoing_call_counts WHERE hour < $1")
            .bind(cutoff)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(calls.rows_affected())
    }
}
