use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::model::{BackupHealth, CheckedServices, DatabaseHealth, QueueHealth};

#[async_trait]
pub trait SystemHealthRepository: Send + Sync {
    async fn database(&self) -> AppResult<DatabaseHealth>;

    async fn queue(&self, now: DateTime<Utc>) -> AppResult<QueueHealth>;

    async fn backups(&self) -> AppResult<BackupHealth>;
}

/// Tries the services this server needs. Results may be up to a minute old,
/// so that reloading the page can't flood them.
#[async_trait]
pub trait ServiceChecks: Send + Sync {
    async fn results(&self) -> CheckedServices;
}
