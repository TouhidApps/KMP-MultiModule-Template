//! How the database and the job queue are doing.

use std::time::Instant;

use app_core::error::AppResult;
use app_domain::system_health::{
    BackupHealth, DatabaseHealth, PoolHealth, QueueHealth, SystemHealthRepository, TableSize,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use super::db_error;

#[derive(Debug, Clone)]
pub struct PgSystemHealthRepository {
    pool: PgPool,
}

impl PgSystemHealthRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn pool_health(&self) -> PoolHealth {
        let open = self.pool.size();
        let idle = u32::try_from(self.pool.num_idle()).unwrap_or(u32::MAX);
        PoolHealth {
            in_use: open.saturating_sub(idle),
            open,
            max: self.pool.options().get_max_connections(),
        }
    }

    async fn tables(&self) -> AppResult<Vec<TableSize>> {
        let rows: Vec<(String, i64, i64)> = sqlx::query_as(
            "SELECT relname::text, n_live_tup, pg_total_relation_size(relid) AS bytes \
             FROM pg_stat_user_tables ORDER BY bytes DESC, relname",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(name, rows, bytes)| TableSize {
                name,
                rows: rows.unsigned_abs(),
                bytes: bytes.unsigned_abs(),
            })
            .collect())
    }
}

#[async_trait]
impl SystemHealthRepository for PgSystemHealthRepository {
    async fn database(&self) -> AppResult<DatabaseHealth> {
        // Before the queries below take a connection themselves.
        let pool = self.pool_health();
        let mut connection = self.pool.acquire().await.map_err(db_error)?;
        let started = Instant::now();
        sqlx::query("SELECT 1")
            .execute(&mut *connection)
            .await
            .map_err(db_error)?;
        let answer_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (version, size, connections, max_connections, migration): (String, i64, i64, i32, i64) =
            sqlx::query_as(
                "SELECT split_part(current_setting('server_version'), ' ', 1), \
                        pg_database_size(current_database()), \
                        (SELECT count(*) FROM pg_stat_activity \
                          WHERE backend_type = 'client backend'), \
                        current_setting('max_connections')::int, \
                        (SELECT COALESCE(max(version), 0) FROM _sqlx_migrations WHERE success)",
            )
            .fetch_one(&mut *connection)
            .await
            .map_err(db_error)?;
        drop(connection);
        Ok(DatabaseHealth {
            version,
            migration,
            size_bytes: size.unsigned_abs(),
            answer_ms,
            pool,
            connections: u32::try_from(connections).unwrap_or(u32::MAX),
            max_connections: max_connections.unsigned_abs(),
            tables: self.tables().await?,
        })
    }

    async fn queue(&self, now: DateTime<Utc>) -> AppResult<QueueHealth> {
        let (due, later, running, failed, oldest_due_at): (
            i64,
            i64,
            i64,
            i64,
            Option<DateTime<Utc>>,
        ) = sqlx::query_as(
            "SELECT count(*) FILTER (WHERE status = 'queued' AND run_at <= $1), \
                    count(*) FILTER (WHERE status = 'queued' AND run_at > $1), \
                    count(*) FILTER (WHERE status = 'running'), \
                    count(*) FILTER (WHERE status = 'dead' \
                                       AND finished_at > $1 - INTERVAL '24 hours'), \
                    min(run_at) FILTER (WHERE status = 'queued' AND run_at <= $1) \
             FROM jobs WHERE status IN ('queued', 'running', 'dead')",
        )
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(QueueHealth {
            due: due.unsigned_abs(),
            later: later.unsigned_abs(),
            running: running.unsigned_abs(),
            failed_today: failed.unsigned_abs(),
            oldest_due_at,
        })
    }

    async fn backups(&self) -> AppResult<BackupHealth> {
        let (last_at, is_scheduled) = sqlx::query_as(
            "SELECT (SELECT max(started_at) FROM backups WHERE status = 'done'), \
                    EXISTS (SELECT 1 FROM job_schedules \
                             WHERE kind = 'backups.create' AND enabled)",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(BackupHealth {
            last_at,
            is_scheduled,
        })
    }
}
