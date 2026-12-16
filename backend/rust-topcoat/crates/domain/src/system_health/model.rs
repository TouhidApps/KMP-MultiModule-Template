use chrono::{DateTime, Duration, Utc};

use crate::shared::ServiceState;

/// The build that answers. With several servers, the one behind this page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerInfo {
    pub version: &'static str,
    /// `None` when the build did not set `APP_COMMIT`.
    pub commit: Option<&'static str>,
    pub started_at: DateTime<Utc>,
}

/// The database connections of this server.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PoolHealth {
    pub in_use: u32,
    /// In use or waiting for work.
    pub open: u32,
    /// `DATABASE_MAX_CONNECTIONS`.
    pub max: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSize {
    pub name: String,
    /// An estimate: counting every row would be slow.
    pub rows: u64,
    /// With indexes and long values.
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatabaseHealth {
    pub version: String,
    /// The number of the last migration that ran.
    pub migration: i64,
    pub size_bytes: u64,
    /// How long a trivial query took.
    pub answer_ms: u64,
    pub pool: PoolHealth,
    /// Of every program that uses the database server.
    pub connections: u32,
    pub max_connections: u32,
    /// Largest first.
    pub tables: Vec<TableSize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueueHealth {
    /// Should run now and wait for a worker.
    pub due: u64,
    /// Planned, or waiting for another try.
    pub later: u64,
    pub running: u64,
    /// Gave up in the last 24 hours.
    pub failed_today: u64,
    pub oldest_due_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedService {
    pub name: &'static str,
    pub state: ServiceState,
    pub took_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedServices {
    pub checked_at: DateTime<Utc>,
    pub services: Vec<CheckedService>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemReport {
    pub checked_at: DateTime<Utc>,
    pub server: ServerInfo,
    pub database: DatabaseHealth,
    pub queue: QueueHealth,
}

impl SystemReport {
    /// A job that is due waits a few seconds at most while workers run.
    const LATE_JOB_MINUTES: i64 = 5;

    /// What needs a look, in words for admins. Empty: all is well.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let (database, queue) = (&self.database, &self.queue);
        let pool = database.pool;
        if nearly_full(pool.in_use, pool.max) {
            problems.push(format!(
                "This server uses {} of its {} database connections. Requests start to wait: raise DATABASE_MAX_CONNECTIONS or look for slow queries.",
                pool.in_use, pool.max
            ));
        }
        if nearly_full(database.connections, database.max_connections) {
            problems.push(format!(
                "{} of the {} connections of the database server are taken. When none is left, servers can't connect.",
                database.connections, database.max_connections
            ));
        }
        let late = queue
            .oldest_due_at
            .map_or(Duration::zero(), |due| self.checked_at - due);
        if late.num_minutes() > Self::LATE_JOB_MINUTES {
            problems.push(format!(
                "A background job has been waiting for {} minutes. Check that a server runs with JOB_WORKERS above 0.",
                late.num_minutes()
            ));
        }
        match queue.failed_today {
            0 => {}
            1 => problems.push("1 job failed for good in the last 24 hours.".to_owned()),
            many => problems.push(format!("{many} jobs failed for good in the last 24 hours.")),
        }
        problems
    }
}

/// 90% or more.
fn nearly_full(used: u32, max: u32) -> bool {
    max > 0 && u64::from(used) * 10 >= u64::from(max) * 9
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};

    use super::*;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).unwrap()
    }

    fn report() -> SystemReport {
        SystemReport {
            checked_at: now(),
            server: ServerInfo {
                version: "1.0.0",
                commit: None,
                started_at: now() - Duration::hours(1),
            },
            database: DatabaseHealth {
                version: "17.2".into(),
                migration: 1,
                size_bytes: 1_000,
                answer_ms: 1,
                pool: PoolHealth {
                    in_use: 2,
                    open: 5,
                    max: 10,
                },
                connections: 12,
                max_connections: 100,
                tables: Vec::new(),
            },
            queue: QueueHealth::default(),
        }
    }

    #[test]
    fn a_quiet_server_has_no_problems() {
        let mut report = report();
        report.queue.due = 3;
        report.queue.oldest_due_at = Some(now() - Duration::minutes(4));
        assert_eq!(report.problems(), Vec::<String>::new());
    }

    #[test]
    fn full_connections_late_and_failed_jobs_are_problems() {
        let mut report = report();
        report.database.pool.in_use = 9;
        report.database.connections = 95;
        report.queue.oldest_due_at = Some(now() - Duration::minutes(12));
        report.queue.failed_today = 1;

        let problems = report.problems();
        assert_eq!(problems.len(), 4, "{problems:?}");
        for (problem, text) in problems.iter().zip([
            "9 of its 10",
            "95 of the 100",
            "waiting for 12 minutes",
            "1 job failed",
        ]) {
            assert!(problem.contains(text), "{problem}");
        }
    }
}
