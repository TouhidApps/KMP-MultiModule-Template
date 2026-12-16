use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{Backup, BackupState};

/// The `backups` table.
#[async_trait]
pub trait BackupRepository: Send + Sync {
    async fn insert(&self, backup: &Backup) -> AppResult<()>;

    async fn set_state(&self, id: Uuid, state: &BackupState) -> AppResult<()>;

    async fn find(&self, id: Uuid) -> AppResult<Option<Backup>>;

    /// Newest first.
    async fn list(&self, page: &PageRequest) -> AppResult<Page<Backup>>;

    /// Marks backups failed that started before `before` and still run: their
    /// server stopped.
    async fn fail_unfinished(
        &self,
        before: DateTime<Utc>,
        now: DateTime<Utc>,
        reason: &str,
    ) -> AppResult<()>;

    /// Finished ones that started before `before`, without the newest that
    /// worked.
    async fn expired(&self, before: DateTime<Utc>) -> AppResult<Vec<Backup>>;

    async fn delete(&self, id: Uuid) -> AppResult<()>;
}

/// Makes copies of the database and keeps them.
#[async_trait]
pub trait BackupStore: Send + Sync {
    /// Whether copies stay on this server's own disk, where one broken disk
    /// takes the database and its backups.
    fn is_local(&self) -> bool;

    /// Copies the database to `key` and returns the size. `Err`: why not, in
    /// words for admins and without a password. Nothing is left at `key` then.
    async fn create(&self, key: &str) -> Result<u64, String>;

    /// `length` bytes from `start`.
    async fn read(&self, key: &str, start: u64, length: u64) -> AppResult<Vec<u8>>;

    /// Deleting a missing copy is not an error.
    async fn delete(&self, key: &str) -> AppResult<()>;
}
