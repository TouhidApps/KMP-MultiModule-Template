use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use uuid::Uuid;

use super::model::{MediaFilter, MediaItem, MediaUse};

/// The library's records. The file itself is in [`crate::files`]; a
/// library row points at it by id.
#[async_trait]
pub trait MediaRepository: Send + Sync {
    /// Newest first, with their files.
    async fn list(&self, filter: &MediaFilter, page: &PageRequest) -> AppResult<Page<MediaItem>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<MediaItem>>;
    /// The library image with these bytes (hex SHA-256), if any.
    async fn find_by_hash(&self, sha256: &str) -> AppResult<Option<MediaItem>>;
    /// Adds the library row for `item.file`, which is already stored.
    async fn insert(&self, item: &MediaItem) -> AppResult<()>;
    /// Saves title and alt text only if the stored revision is
    /// `item.revision - 1`.
    async fn update(&self, item: &MediaItem) -> AppResult<bool>;
    /// Removes the library row (not the file).
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
}

/// Where content uses an image, by its library path.
#[async_trait]
pub trait MediaUsage: Send + Sync {
    async fn uses_of(&self, path: &str) -> AppResult<Vec<MediaUse>>;
}
