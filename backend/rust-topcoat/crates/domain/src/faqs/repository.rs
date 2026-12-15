use app_core::error::AppResult;
use async_trait::async_trait;
use uuid::Uuid;

use super::model::Faq;

#[async_trait]
pub trait FaqRepository: Send + Sync {
    /// Every FAQ, hidden ones included, by position then creation time.
    /// At most [`super::MAX_FAQS`].
    async fn list(&self) -> AppResult<Vec<Faq>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<Faq>>;
    async fn insert(&self, faq: &Faq) -> AppResult<()>;
    /// Saves `faq` only if the stored revision is `faq.revision - 1`.
    /// `false` when someone else saved in between (or the FAQ is gone).
    async fn update(&self, faq: &Faq) -> AppResult<bool>;
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
    /// Sets each FAQ's position; unknown ids are skipped.
    async fn set_positions(&self, positions: &[(Uuid, u32)]) -> AppResult<()>;
    /// Adds `faqs` in one transaction, first deleting every FAQ when
    /// `replace` is set. All or nothing.
    async fn import(&self, faqs: &[Faq], replace: bool) -> AppResult<()>;
}
