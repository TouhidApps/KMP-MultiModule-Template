use app_core::error::AppResult;
use async_trait::async_trait;
use uuid::Uuid;

use super::model::{AcceptanceCount, LegalAcceptance, LegalDocType, LegalVersion};

#[async_trait]
pub trait LegalRepository: Send + Sync {
    /// Every version of a document, drafts included. Versions are rare
    /// (a few a year), so this is never large.
    async fn versions(&self, doc_type: LegalDocType) -> AppResult<Vec<LegalVersion>>;
    async fn get(&self, id: Uuid) -> AppResult<Option<LegalVersion>>;
    /// A new draft. A second draft of the same document, or a taken version
    /// number, returns `Conflict`.
    async fn insert(&self, version: &LegalVersion) -> AppResult<()>;
    /// Saves a draft (or publishes it, when `version.published_at` is set),
    /// only if it is still a draft at revision `version.revision - 1`.
    async fn save_draft(&self, version: &LegalVersion) -> AppResult<bool>;
    /// Deletes a draft; published versions are never deleted.
    async fn delete_draft(&self, id: Uuid) -> AppResult<bool>;

    /// The highest version of each document the user accepted.
    async fn accepted_versions(&self, user_id: Uuid) -> AppResult<Vec<(LegalDocType, u32)>>;
    /// `false` when the user had already accepted this version.
    async fn record_acceptance(&self, acceptance: &LegalAcceptance) -> AppResult<bool>;
    async fn acceptance_counts(&self, doc_type: LegalDocType) -> AppResult<Vec<AcceptanceCount>>;
}
