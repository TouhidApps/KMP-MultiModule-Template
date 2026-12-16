//! API calls per hour, busy callers and refused calls.

use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use app_domain::rate_limits::{
    BlockedCall, CallCounts, CallTally, Caller, CallerKind, RateLimitRepository,
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgRateLimitRepository {
    pool: PgPool,
}

impl PgRateLimitRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct BlockedRow {
    id: Uuid,
    kind: String,
    caller: String,
    route: String,
    times: i64,
    last_at: DateTime<Utc>,
}

impl BlockedRow {
    fn into_call(self) -> AppResult<BlockedCall> {
        Ok(BlockedCall {
            id: self.id,
            caller: Caller {
                kind: self.kind.parse()?,
                id: self.caller,
            },
            route: self.route,
            times: self.times.unsigned_abs(),
            last_at: self.last_at,
        })
    }
}

fn big(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn tally(calls: i64, blocked: i64) -> CallTally {
    CallTally {
        calls: calls.unsigned_abs(),
        blocked: blocked.unsigned_abs(),
    }
}

async fn save_callers(tx: &mut Transaction<'_, Postgres>, counts: &CallCounts) -> AppResult<()> {
    let rows = || counts.callers.iter();
    sqlx::query(
        "INSERT INTO api_callers AS c (hour, kind, caller, calls, blocked) \
         SELECT * FROM UNNEST($1::timestamptz[], $2::text[], $3::text[], $4::bigint[], \
             $5::bigint[]) \
         ON CONFLICT (hour, kind, caller) DO UPDATE SET \
             calls = c.calls + EXCLUDED.calls, blocked = c.blocked + EXCLUDED.blocked",
    )
    .bind(rows().map(|((hour, _), _)| *hour).collect::<Vec<_>>())
    .bind(
        rows()
            .map(|((_, caller), _)| caller.kind.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(
        rows()
            .map(|((_, caller), _)| caller.id.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(rows().map(|(_, sum)| big(sum.calls)).collect::<Vec<_>>())
    .bind(rows().map(|(_, sum)| big(sum.blocked)).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

async fn save_blocked(tx: &mut Transaction<'_, Postgres>, counts: &CallCounts) -> AppResult<()> {
    let rows = || counts.blocked.iter();
    sqlx::query(
        "INSERT INTO blocked_api_calls AS b (id, hour, kind, caller, route, times, last_at) \
         SELECT * FROM UNNEST($1::uuid[], $2::timestamptz[], $3::text[], $4::text[], \
             $5::text[], $6::bigint[], $7::timestamptz[]) \
         ON CONFLICT (hour, kind, caller, route) DO UPDATE SET \
             times = b.times + EXCLUDED.times, last_at = GREATEST(b.last_at, EXCLUDED.last_at)",
    )
    .bind(rows().map(|_| Uuid::now_v7()).collect::<Vec<_>>())
    .bind(rows().map(|((hour, _, _), _)| *hour).collect::<Vec<_>>())
    .bind(
        rows()
            .map(|((_, caller, _), _)| caller.kind.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(
        rows()
            .map(|((_, caller, _), _)| caller.id.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(
        rows()
            .map(|((_, _, route), _)| route.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(rows().map(|(_, sum)| big(sum.times)).collect::<Vec<_>>())
    .bind(rows().map(|(_, sum)| sum.last_at).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

#[async_trait]
impl RateLimitRepository for PgRateLimitRepository {
    async fn save(&self, counts: &CallCounts) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        for (hour, sum) in &counts.traffic {
            sqlx::query(
                "INSERT INTO api_call_counts AS c (hour, calls, blocked) VALUES ($1, $2, $3) \
                 ON CONFLICT (hour) DO UPDATE SET \
                     calls = c.calls + EXCLUDED.calls, blocked = c.blocked + EXCLUDED.blocked",
            )
            .bind(hour)
            .bind(big(sum.calls))
            .bind(big(sum.blocked))
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        if !counts.callers.is_empty() {
            save_callers(&mut tx, counts).await?;
        }
        if !counts.blocked.is_empty() {
            save_blocked(&mut tx, counts).await?;
        }
        tx.commit().await.map_err(db_error)
    }

    async fn days(&self, since: DateTime<Utc>) -> AppResult<Vec<(NaiveDate, CallTally)>> {
        let rows: Vec<(NaiveDate, i64, i64)> = sqlx::query_as(
            "SELECT (hour AT TIME ZONE 'UTC')::date AS day, sum(calls)::bigint, \
                    sum(blocked)::bigint \
             FROM api_call_counts WHERE hour >= $1 GROUP BY day ORDER BY day",
        )
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(day, calls, blocked)| (day, tally(calls, blocked)))
            .collect())
    }

    async fn top_callers(
        &self,
        kind: CallerKind,
        since: DateTime<Utc>,
        limit: u32,
    ) -> AppResult<Vec<(Caller, CallTally)>> {
        let rows: Vec<(String, i64, i64)> = sqlx::query_as(
            "SELECT caller, sum(calls)::bigint AS calls, sum(blocked)::bigint \
             FROM api_callers WHERE kind = $1 AND hour >= $2 \
             GROUP BY caller ORDER BY calls DESC, caller LIMIT $3",
        )
        .bind(kind.as_str())
        .bind(since)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(id, calls, blocked)| (Caller { kind, id }, tally(calls, blocked)))
            .collect())
    }

    async fn blocked(
        &self,
        kind: Option<CallerKind>,
        page: &PageRequest,
    ) -> AppResult<Page<BlockedCall>> {
        let rows: Vec<BlockedRow> = sqlx::query_as(
            "SELECT id, kind, caller, route, times, last_at FROM blocked_api_calls \
             WHERE ($1::text IS NULL OR kind = $1) \
               AND ($2::timestamptz IS NULL OR (last_at, id) < ($2, $3)) \
             ORDER BY last_at DESC, id DESC LIMIT $4",
        )
        .bind(kind.map(CallerKind::as_str))
        .bind(page.after.map(|cursor| cursor.created_at))
        .bind(page.after.map(|cursor| cursor.id))
        .bind(page.fetch_size())
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let items = rows
            .into_iter()
            .map(BlockedRow::into_call)
            .collect::<AppResult<_>>()?;
        Ok(Page::from_rows(items, page))
    }

    async fn forget(&self, caller: &Caller) -> AppResult<()> {
        for sql in [
            "DELETE FROM api_callers WHERE kind = $1 AND caller = $2",
            "DELETE FROM blocked_api_calls WHERE kind = $1 AND caller = $2",
        ] {
            sqlx::query(sql)
                .bind(caller.kind.as_str())
                .bind(&caller.id)
                .execute(&self.pool)
                .await
                .map_err(db_error)?;
        }
        Ok(())
    }

    async fn delete_before(&self, cutoff: DateTime<Utc>) -> AppResult<u64> {
        let mut deleted = 0;
        for sql in [
            "DELETE FROM api_callers WHERE hour < $1",
            "DELETE FROM blocked_api_calls WHERE hour < $1",
            "DELETE FROM api_call_counts WHERE hour < $1",
        ] {
            let done = sqlx::query(sql)
                .bind(cutoff)
                .execute(&self.pool)
                .await
                .map_err(db_error)?;
            deleted += done.rows_affected();
        }
        Ok(deleted)
    }
}
