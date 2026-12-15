use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{Banner, BannerFilter};

#[async_trait]
pub trait BannerRepository: Send + Sync {
    /// Newest first, filtered by status as of `now` and by placement.
    async fn list(
        &self,
        filter: &BannerFilter,
        now: DateTime<Utc>,
        page: &PageRequest,
    ) -> AppResult<Page<Banner>>;
    /// Every banner shown at `now` (active, started, not ended), in every
    /// placement and for every platform; the service sorts and filters.
    async fn live(&self, now: DateTime<Utc>) -> AppResult<Vec<Banner>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<Banner>>;
    async fn insert(&self, banner: &Banner) -> AppResult<()>;
    /// Saves `banner` only if the stored revision is `banner.revision - 1`.
    /// Never changes `clicks`. `false` when someone else saved in between
    /// (or the banner is gone).
    async fn update(&self, banner: &Banner) -> AppResult<bool>;
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
    /// Adds one click if the banner is live at `now`. `false` otherwise.
    async fn add_click(&self, id: Uuid, now: DateTime<Utc>) -> AppResult<bool>;
}
