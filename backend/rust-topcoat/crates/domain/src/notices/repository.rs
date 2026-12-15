use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{Notice, NoticeFilter};

#[async_trait]
pub trait NoticeRepository: Send + Sync {
    /// Newest first, filtered by status as of `now`.
    async fn list(
        &self,
        filter: &NoticeFilter,
        now: DateTime<Utc>,
        page: &PageRequest,
    ) -> AppResult<Page<Notice>>;
    /// Every notice shown at `now` (active, started, not ended), for every
    /// platform; the service sorts and filters them.
    async fn live(&self, now: DateTime<Utc>) -> AppResult<Vec<Notice>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<Notice>>;
    async fn insert(&self, notice: &Notice) -> AppResult<()>;
    /// Saves `notice` only if the stored revision is `notice.revision - 1`.
    /// `false` when someone else saved in between (or the notice is gone).
    async fn update(&self, notice: &Notice) -> AppResult<bool>;
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
}
