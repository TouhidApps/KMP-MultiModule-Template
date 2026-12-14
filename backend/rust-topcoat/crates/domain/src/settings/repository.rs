use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::StoredSettings;

#[async_trait]
pub trait SettingsRepository: Send + Sync {
    /// Every stored value and the current version, in one read.
    async fn load(&self) -> AppResult<StoredSettings>;
    /// Stores `changes` (`key`, stored text) and returns the new version.
    /// Atomic: all values and the version change together.
    async fn save(
        &self,
        changes: &[(String, String)],
        admin_id: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<i64>;
}
