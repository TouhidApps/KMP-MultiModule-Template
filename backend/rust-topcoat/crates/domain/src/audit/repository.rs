use app_core::{
    error::AppResult,
    pagination::{Page, PageRequest},
};
use async_trait::async_trait;

use super::model::{AuditEntry, AuditFilter};

#[async_trait]
pub trait AuditRepository: Send + Sync {
    async fn insert(&self, entry: &AuditEntry) -> AppResult<()>;

    /// Newest first, `(created_at DESC, id DESC)`.
    async fn list(&self, filter: &AuditFilter, page: &PageRequest) -> AppResult<Page<AuditEntry>>;
}
