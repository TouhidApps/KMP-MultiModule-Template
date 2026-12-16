//! Web analytics: counts per day.

use app_core::error::AppResult;
use app_domain::web_analytics::{WebAnalyticsRepository, WebCounts, WebKind};
use async_trait::async_trait;
use chrono::NaiveDate;
use sqlx::PgPool;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgWebAnalyticsRepository {
    pool: PgPool,
}

impl PgWebAnalyticsRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn unsigned<T>(rows: Vec<(T, i64)>) -> Vec<(T, u64)> {
    rows.into_iter()
        .map(|(name, count)| (name, count.unsigned_abs()))
        .collect()
}

#[async_trait]
impl WebAnalyticsRepository for PgWebAnalyticsRepository {
    async fn save(&self, counts: &WebCounts, max_names: u32) -> AppResult<()> {
        let days: Vec<NaiveDate> = counts.0.keys().map(|(day, ..)| *day).collect();
        let kinds: Vec<&str> = counts.0.keys().map(|(_, kind, _)| kind.as_str()).collect();
        let names: Vec<&str> = counts.0.keys().map(|(.., name)| name.as_str()).collect();
        let values: Vec<i64> = counts
            .0
            .values()
            .map(|count| i64::try_from(*count).unwrap_or(i64::MAX))
            .collect();
        // Sorted, so two servers never wait for each other's rows.
        sqlx::query(
            "WITH full_kinds AS ( \
                 SELECT day, kind FROM web_counts WHERE day = ANY($1) \
                 GROUP BY day, kind HAVING count(*) >= $5) \
             INSERT INTO web_counts AS c (day, kind, name, count) \
             SELECT n.day, n.kind, n.name, n.count \
             FROM UNNEST($1::date[], $2::text[], $3::text[], $4::bigint[]) \
                 AS n (day, kind, name, count) \
             WHERE NOT EXISTS (SELECT 1 FROM full_kinds AS f \
                               WHERE f.day = n.day AND f.kind = n.kind) \
                OR EXISTS (SELECT 1 FROM web_counts AS e \
                           WHERE e.kind = n.kind AND e.day = n.day AND e.name = n.name) \
             ORDER BY n.day, n.kind, n.name \
             ON CONFLICT (kind, day, name) DO UPDATE SET count = c.count + EXCLUDED.count",
        )
        .bind(days)
        .bind(kinds)
        .bind(names)
        .bind(values)
        .bind(i64::from(max_names))
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(())
    }

    async fn per_day(&self, kind: WebKind, since: NaiveDate) -> AppResult<Vec<(NaiveDate, u64)>> {
        sqlx::query_as(
            "SELECT day, sum(count)::bigint FROM web_counts \
             WHERE kind = $1 AND day >= $2 GROUP BY day ORDER BY day",
        )
        .bind(kind.as_str())
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map(unsigned)
        .map_err(db_error)
    }

    async fn top(
        &self,
        kind: WebKind,
        since: NaiveDate,
        limit: u32,
    ) -> AppResult<Vec<(String, u64)>> {
        sqlx::query_as(
            "SELECT name, sum(count)::bigint AS total FROM web_counts \
             WHERE kind = $1 AND day >= $2 \
             GROUP BY name ORDER BY total DESC, name LIMIT $3",
        )
        .bind(kind.as_str())
        .bind(since)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map(unsigned)
        .map_err(db_error)
    }

    async fn delete_before(&self, day: NaiveDate) -> AppResult<u64> {
        sqlx::query("DELETE FROM web_counts WHERE day < $1")
            .bind(day)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected())
            .map_err(db_error)
    }
}
