//! App analytics: counts per day and the installs active on each day.

use app_core::error::AppResult;
use app_domain::{
    app_analytics::{
        AppAnalyticsRepository, EventBatch, EventCount, EventKey, EventKind, VersionCount,
    },
    app_status::Platform,
};
use async_trait::async_trait;
use chrono::NaiveDate;
use sqlx::PgPool;

use super::db_error;

/// More different versions than this are not read: no app has them.
const MAX_VERSIONS: i64 = 1_000;

#[derive(Debug, Clone)]
pub struct PgAppAnalyticsRepository {
    pool: PgPool,
}

impl PgAppAnalyticsRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct CountRow {
    name: String,
    screen: String,
    element: String,
    total: i64,
}

/// The event name of a kind; `NULL` for business events, which the queries
/// read as "every other name".
fn name_of(kind: EventKind) -> Option<&'static str> {
    match kind {
        EventKind::ScreenView => Some(EventKind::SCREEN_VIEW),
        EventKind::Click => Some(EventKind::CLICK),
        EventKind::Business => None,
    }
}

#[async_trait]
impl AppAnalyticsRepository for PgAppAnalyticsRepository {
    async fn record(&self, batch: &EventBatch, day: NaiveDate, max_names: u32) -> AppResult<()> {
        let names: Vec<&str> = batch.counts.keys().map(|key| key.name.as_str()).collect();
        let screens: Vec<&str> = batch.counts.keys().map(|key| key.screen.as_str()).collect();
        let elements: Vec<&str> = batch
            .counts
            .keys()
            .map(|key| key.element.as_str())
            .collect();
        let counts: Vec<i64> = batch
            .counts
            .values()
            .map(|count| i64::from(*count))
            .collect();

        let mut tx = self.pool.begin().await.map_err(db_error)?;
        // The install first and the shared counts last: every phone updates
        // the same few rows, so they are locked only until the commit below.
        if let Some(install) = &batch.install {
            sqlx::query(
                "INSERT INTO app_active_installs AS a (day, install, platform, app_version) \
                 VALUES ($1, $2, $3, $4) \
                 ON CONFLICT (day, install) DO UPDATE \
                     SET platform = EXCLUDED.platform, app_version = EXCLUDED.app_version \
                     WHERE (a.platform, a.app_version) \
                         IS DISTINCT FROM (EXCLUDED.platform, EXCLUDED.app_version)",
            )
            .bind(day)
            .bind(install.as_slice())
            .bind(batch.platform.as_str())
            .bind(&batch.app_version)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        // Sorted, so two requests never wait for each other's rows.
        sqlx::query(
            "INSERT INTO app_event_counts AS c (day, platform, name, screen, element, count) \
             SELECT $1, $2, n.name, n.screen, n.element, n.count \
             FROM UNNEST($3::text[], $4::text[], $5::text[], $6::bigint[]) \
                 AS n (name, screen, element, count) \
             WHERE (SELECT count(*) FROM app_event_counts WHERE day = $1) < $7 \
                OR EXISTS (SELECT 1 FROM app_event_counts AS e \
                           WHERE e.day = $1 AND e.platform = $2 AND e.name = n.name \
                             AND e.screen = n.screen AND e.element = n.element) \
             ORDER BY n.name, n.screen, n.element \
             ON CONFLICT (day, platform, name, screen, element) \
                 DO UPDATE SET count = c.count + EXCLUDED.count",
        )
        .bind(day)
        .bind(batch.platform.as_str())
        .bind(names)
        .bind(screens)
        .bind(elements)
        .bind(counts)
        .bind(i64::from(max_names))
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }

    async fn active(&self, since: NaiveDate, platform: Option<Platform>) -> AppResult<u64> {
        let installs: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT install) FROM app_active_installs \
             WHERE day >= $1 AND ($2::text IS NULL OR platform = $2)",
        )
        .bind(since)
        .bind(platform.map(Platform::as_str))
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(installs.unsigned_abs())
    }

    async fn active_per_day(
        &self,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<Vec<(NaiveDate, u64)>> {
        let rows: Vec<(NaiveDate, i64)> = sqlx::query_as(
            "SELECT day, count(*) FROM app_active_installs \
             WHERE day >= $1 AND ($2::text IS NULL OR platform = $2) \
             GROUP BY day ORDER BY day",
        )
        .bind(since)
        .bind(platform.map(Platform::as_str))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(day, installs)| (day, installs.unsigned_abs()))
            .collect())
    }

    async fn versions(
        &self,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<Vec<VersionCount>> {
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT platform, app_version, count(*) FROM ( \
                 SELECT DISTINCT ON (install) platform, app_version FROM app_active_installs \
                 WHERE day >= $1 AND ($2::text IS NULL OR platform = $2) \
                 ORDER BY install, day DESC \
             ) AS latest \
             GROUP BY platform, app_version \
             ORDER BY count(*) DESC, platform, app_version DESC LIMIT $3",
        )
        .bind(since)
        .bind(platform.map(Platform::as_str))
        .bind(MAX_VERSIONS)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter()
            .map(|(platform, app_version, installs)| {
                Ok(VersionCount {
                    platform: platform.parse()?,
                    app_version,
                    installs: installs.unsigned_abs(),
                })
            })
            .collect()
    }

    async fn total(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
    ) -> AppResult<u64> {
        let total: i64 = sqlx::query_scalar(
            "SELECT COALESCE(sum(count), 0)::bigint FROM app_event_counts \
             WHERE day >= $1 AND ($2::text IS NULL OR platform = $2) \
               AND (name = $3 OR ($3::text IS NULL AND name NOT IN ('screen_view', 'ui_click')))",
        )
        .bind(since)
        .bind(platform.map(Platform::as_str))
        .bind(name_of(kind))
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(total.unsigned_abs())
    }

    async fn top(
        &self,
        kind: EventKind,
        since: NaiveDate,
        platform: Option<Platform>,
        limit: u32,
    ) -> AppResult<Vec<EventCount>> {
        let rows: Vec<CountRow> = sqlx::query_as(
            "SELECT name, screen, element, sum(count)::bigint AS total FROM app_event_counts \
             WHERE day >= $1 AND ($2::text IS NULL OR platform = $2) \
               AND (name = $3 OR ($3::text IS NULL AND name NOT IN ('screen_view', 'ui_click'))) \
             GROUP BY name, screen, element \
             ORDER BY total DESC, name, screen, element LIMIT $4",
        )
        .bind(since)
        .bind(platform.map(Platform::as_str))
        .bind(name_of(kind))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|row| EventCount {
                key: EventKey {
                    name: row.name,
                    screen: row.screen,
                    element: row.element,
                },
                count: row.total.unsigned_abs(),
            })
            .collect())
    }

    async fn delete_before(&self, day: NaiveDate) -> AppResult<u64> {
        let mut deleted = 0;
        for statement in [
            "DELETE FROM app_event_counts WHERE day < $1",
            "DELETE FROM app_active_installs WHERE day < $1",
        ] {
            deleted += sqlx::query(statement)
                .bind(day)
                .execute(&self.pool)
                .await
                .map_err(db_error)?
                .rows_affected();
        }
        Ok(deleted)
    }
}
