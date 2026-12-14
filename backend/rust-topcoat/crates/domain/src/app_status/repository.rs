use app_core::error::AppResult;
use async_trait::async_trait;

use super::model::{Maintenance, Platform, ReleasePolicy};

#[async_trait]
pub trait AppStatusRepository: Send + Sync {
    async fn release_policy(&self, platform: Platform) -> AppResult<Option<ReleasePolicy>>;
    async fn release_policies(&self) -> AppResult<Vec<ReleasePolicy>>;
    async fn save_release_policy(&self, policy: &ReleasePolicy) -> AppResult<()>;
    async fn maintenance(&self) -> AppResult<Maintenance>;
    async fn save_maintenance(&self, maintenance: &Maintenance) -> AppResult<()>;
}
