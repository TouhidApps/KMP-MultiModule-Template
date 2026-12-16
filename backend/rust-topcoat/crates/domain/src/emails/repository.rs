use app_core::error::AppResult;
use async_trait::async_trait;

use super::model::SavedEmail;

#[async_trait]
pub trait EmailTemplateRepository: Send + Sync {
    /// Every email an admin has changed.
    async fn all(&self) -> AppResult<Vec<SavedEmail>>;
    async fn get(&self, key: &str) -> AppResult<Option<SavedEmail>>;
    /// Writes over revision `email.revision - 1` (0: not saved before);
    /// `false` when someone else saved meanwhile.
    async fn save(&self, email: &SavedEmail) -> AppResult<bool>;
}
