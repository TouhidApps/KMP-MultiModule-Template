use app_core::error::AppResult;
use async_trait::async_trait;
use uuid::Uuid;

use super::model::{Page, PageSummary};

#[async_trait]
pub trait PageRepository: Send + Sync {
    /// Every page, drafts included, by slug. At most [`super::MAX_PAGES`].
    async fn list(&self) -> AppResult<Vec<PageSummary>>;
    async fn count(&self) -> AppResult<u32>;
    async fn get(&self, id: Uuid) -> AppResult<Option<Page>>;
    async fn by_slug(&self, slug: &str) -> AppResult<Option<Page>>;
    /// A slug already taken returns `Conflict`.
    async fn insert(&self, page: &Page) -> AppResult<()>;
    /// Saves `page` only if the stored revision is `page.revision - 1`.
    /// `false` when someone else saved in between (or the page is gone).
    async fn update(&self, page: &Page) -> AppResult<bool>;
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
}
