use app_core::error::{AppError, AppResult};
use async_trait::async_trait;
use uuid::Uuid;

use super::model::{BuiltinRole, Role, RoleSummary};

/// Roles are few (tens at most), so they are listed without pagination.
#[async_trait]
pub trait RoleRepository: Send + Sync {
    /// Built-in roles first, then by name.
    async fn list(&self) -> AppResult<Vec<RoleSummary>>;
    async fn find(&self, id: Uuid) -> AppResult<Option<Role>>;
    /// Fails with `conflict` when another role has the same name (any case).
    async fn insert(&self, role: &Role) -> AppResult<()>;
    /// Replaces name, description and permissions. `false` when not found.
    async fn update(&self, role: &Role) -> AppResult<bool>;
    /// `false` when not found.
    async fn delete(&self, id: Uuid) -> AppResult<bool>;
    /// Admins of any status that have this role.
    async fn admin_count(&self, id: Uuid) -> AppResult<u64>;

    /// Built-in roles are created by the first migration, so a missing one is
    /// a broken database, not a user error.
    async fn builtin(&self, role: BuiltinRole) -> AppResult<Role> {
        self.find(role.id())
            .await?
            .ok_or_else(|| AppError::internal(format!("built-in role `{}` is missing", role.key())))
    }
}
