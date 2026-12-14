use app_core::error::AppResult;
use async_trait::async_trait;
use uuid::Uuid;

use super::StoredFile;

/// Where the bytes live: a local folder or an S3-compatible bucket. Keys are
/// always checked with [`super::is_valid_key`] before they reach it.
#[async_trait]
pub trait FileStorage: Send + Sync {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> AppResult<()>;
    /// `None` when there is no such object.
    async fn get(&self, key: &str) -> AppResult<Option<Vec<u8>>>;
    /// Deleting a missing object is not an error.
    async fn delete(&self, key: &str) -> AppResult<()>;
}

/// The `files` table: one row per stored object.
#[async_trait]
pub trait FileRepository: Send + Sync {
    async fn insert(&self, file: &StoredFile) -> AppResult<()>;
    async fn find(&self, id: Uuid) -> AppResult<Option<StoredFile>>;
    async fn find_by_key(&self, key: &str) -> AppResult<Option<StoredFile>>;
    async fn delete(&self, id: Uuid) -> AppResult<()>;
}
