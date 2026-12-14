use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::model::{FeatureRule, StoredFeature};

#[async_trait]
pub trait FeatureRepository: Send + Sync {
    /// Every switch an admin changed. Switches never changed have no row.
    async fn load(&self) -> AppResult<Vec<StoredFeature>>;
    /// Stores the rule of one switch, replacing the previous one.
    async fn save(
        &self,
        key: &str,
        rule: &FeatureRule,
        admin_id: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()>;
}
