use app_core::error::AppResult;
use async_trait::async_trait;
use uuid::Uuid;

use super::model::Landing;

#[async_trait]
pub trait LandingRepository: Send + Sync {
    /// `None` until the first save.
    async fn get(&self) -> AppResult<Option<Landing>>;

    /// Saves only if the stored revision is `landing.revision - 1` (0: nothing
    /// is stored). `false` when someone else saved in between.
    async fn save(&self, landing: &Landing, by: Uuid) -> AppResult<bool>;
}
