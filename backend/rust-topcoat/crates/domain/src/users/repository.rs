use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use uuid::Uuid;

use super::model::{AppUser, UserFilter, UserStats, UserStatus};

#[async_trait]
pub trait UserRepository: Send + Sync {
    /// Newest first, `(created_at DESC, id DESC)`.
    async fn list(&self, filter: &UserFilter, page: &PageRequest) -> AppResult<Page<AppUser>>;
    async fn find(&self, id: Uuid) -> AppResult<Option<AppUser>>;
    /// Returns `false` when no user has this id.
    async fn set_status(&self, id: Uuid, status: UserStatus) -> AppResult<bool>;
    async fn stats(&self) -> AppResult<UserStats>;
}
