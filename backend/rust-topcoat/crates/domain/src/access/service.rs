use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
};
use uuid::Uuid;

use super::{
    catalog::PermissionCatalog,
    model::{Role, RoleInput, RoleSummary},
    permissions::MANAGE,
    repository::RoleRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::{Actor, PermissionSet},
};

pub struct RolesService {
    roles: Arc<dyn RoleRepository>,
    audit: Arc<AuditService>,
    catalog: Arc<PermissionCatalog>,
    clock: Arc<dyn Clock>,
}

impl RolesService {
    pub fn new(
        roles: Arc<dyn RoleRepository>,
        audit: Arc<AuditService>,
        catalog: Arc<PermissionCatalog>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            roles,
            audit,
            catalog,
            clock,
        }
    }

    #[must_use]
    pub fn catalog(&self) -> &PermissionCatalog {
        &self.catalog
    }

    pub async fn list(&self) -> AppResult<Vec<RoleSummary>> {
        self.roles.list().await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<Role> {
        self.roles.find(id).await?.ok_or(AppError::NotFound)
    }

    pub async fn create(&self, actor: &Actor, input: &RoleInput) -> AppResult<Role> {
        actor.require(MANAGE)?;
        let (name, description, permissions) = input.validate(&self.catalog)?;
        require_covered(actor, &permissions)?;
        let role = Role {
            id: Uuid::now_v7(),
            builtin: None,
            name,
            description,
            permissions,
            created_at: self.clock.now(),
        };
        self.roles.insert(&role).await.map_err(name_taken)?;
        self.audit
            .record(actor, AuditAction::RoleCreated, Some(role.name.clone()))
            .await?;
        Ok(role)
    }

    pub async fn update(&self, actor: &Actor, id: Uuid, input: &RoleInput) -> AppResult<Role> {
        actor.require(MANAGE)?;
        let current = self.get(id).await?;
        if current.is_owner() {
            return Err(AppError::Conflict(
                "The Owner role always has every permission.".into(),
            ));
        }
        if !actor.permissions.covers(&current.permissions) {
            return Err(AppError::Forbidden);
        }
        let (name, description, permissions) = input.validate(&self.catalog)?;
        require_covered(actor, &permissions)?;
        let role = Role {
            name,
            description,
            permissions,
            ..current
        };
        if !self.roles.update(&role).await.map_err(name_taken)? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(actor, AuditAction::RoleUpdated, Some(role.name.clone()))
            .await?;
        Ok(role)
    }

    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let role = self.get(id).await?;
        if role.builtin.is_some() {
            return Err(AppError::Conflict(
                "Built-in roles cannot be deleted.".into(),
            ));
        }
        match self.roles.admin_count(id).await? {
            0 => {}
            1 => {
                return Err(AppError::Conflict(
                    "1 admin has this role. Give them another role first.".into(),
                ));
            }
            count => {
                return Err(AppError::Conflict(format!(
                    "{count} admins have this role. Give them another role first."
                )));
            }
        }
        if !self.roles.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(actor, AuditAction::RoleDeleted, Some(role.name))
            .await?;
        Ok(())
    }
}

/// Nobody may grant a permission they do not hold themselves.
fn require_covered(actor: &Actor, permissions: &PermissionSet) -> AppResult<()> {
    if actor.permissions.covers(permissions) {
        Ok(())
    } else {
        Err(AppError::field(
            "permissions",
            "You can only grant permissions that you have yourself.",
        ))
    }
}

fn name_taken(error: AppError) -> AppError {
    match error {
        AppError::Conflict(_) => AppError::field("name", "A role with this name already exists."),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use app_core::pagination::PageRequest;

    use super::*;
    use crate::{
        access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, testing::InMemory,
        users::permissions as users,
    };

    fn input(name: &str, permissions: &[&str]) -> RoleInput {
        RoleInput {
            name: name.into(),
            description: "Helps users".into(),
            permissions: permissions.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor()
    }

    #[tokio::test]
    async fn creates_a_role_and_audits_it() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.roles_service();

        let role = service
            .create(
                &owner,
                &input("  Support ", &["users.view", "users.manage"]),
            )
            .await
            .unwrap();

        assert_eq!(role.name, "Support");
        assert!(role.permissions.contains(users::MANAGE));
        assert_eq!(service.list().await.unwrap().len(), 4);
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::RoleCreated);
    }

    #[tokio::test]
    async fn managing_a_feature_also_grants_viewing_it() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;

        let role = fakes
            .roles_service()
            .create(&owner, &input("Support", &["users.manage"]))
            .await
            .unwrap();

        assert!(role.permissions.contains(users::VIEW));
    }

    #[tokio::test]
    async fn rejects_unknown_permissions_and_duplicate_names() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.roles_service();

        let unknown = service
            .create(&owner, &input("Support", &["nope.manage"]))
            .await
            .unwrap_err();
        let duplicate = service
            .create(&owner, &input("viewer", &[]))
            .await
            .unwrap_err();

        assert_eq!(unknown.code(), "validation_error");
        let AppError::Validation(fields) = duplicate else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("name"));
    }

    #[tokio::test]
    async fn nobody_grants_a_permission_they_do_not_have() {
        let fakes = InMemory::new();
        let limited = fakes
            .add_admin_with_permissions("lead@example.com", &["roles.manage", "users.view"])
            .await
            .actor();
        let service = fakes.roles_service();

        let escalation = service
            .create(&limited, &input("Support", &["users.manage"]))
            .await
            .unwrap_err();
        let allowed = service
            .create(&limited, &input("Reader", &["users.view"]))
            .await;

        let AppError::Validation(fields) = escalation else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("permissions"));
        assert!(allowed.is_ok());
    }

    #[tokio::test]
    async fn nobody_edits_a_role_stronger_than_their_own() {
        let fakes = InMemory::new();
        let lead = fakes
            .add_admin_with_permissions("lead@example.com", &["roles.manage", "users.view"])
            .await
            .actor();

        let result = fakes
            .roles_service()
            .update(
                &lead,
                BuiltinRole::Admin.id(),
                &input("Admin", &["users.view"]),
            )
            .await;

        assert_eq!(result.unwrap_err().code(), "forbidden");
    }

    #[tokio::test]
    async fn the_owner_role_cannot_be_edited_and_built_ins_cannot_be_deleted() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.roles_service();

        let edit_owner = service
            .update(&owner, BuiltinRole::Owner.id(), &input("Boss", &[]))
            .await
            .unwrap_err();
        let delete_viewer = service
            .delete(&owner, BuiltinRole::Viewer.id())
            .await
            .unwrap_err();
        let edit_viewer = service
            .update(
                &owner,
                BuiltinRole::Viewer.id(),
                &input("Viewer", &["users.view"]),
            )
            .await
            .unwrap();

        assert_eq!(edit_owner.code(), "conflict");
        assert_eq!(delete_viewer.code(), "conflict");
        assert_eq!(
            edit_viewer.permissions,
            PermissionSet::from_keys(["users.view"])
        );
    }

    #[tokio::test]
    async fn a_role_in_use_cannot_be_deleted() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.roles_service();
        let role = service
            .create(&owner, &input("Support", &["users.view"]))
            .await
            .unwrap();
        let member = fakes
            .add_admin("member@example.com", AdminStatus::Active)
            .await;
        fakes.admins.assign_role(member.id, role.id);

        let in_use = service.delete(&owner, role.id).await.unwrap_err();
        fakes
            .admins
            .assign_role(member.id, BuiltinRole::Viewer.id());
        service.delete(&owner, role.id).await.unwrap();

        assert_eq!(in_use.code(), "conflict");
        assert_eq!(service.get(role.id).await.unwrap_err().code(), "not_found");
    }

    #[tokio::test]
    async fn managing_roles_needs_the_permission() {
        let fakes = InMemory::new();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();

        let result = fakes
            .roles_service()
            .create(&viewer, &input("Support", &[]))
            .await;

        assert_eq!(result.unwrap_err().code(), "forbidden");
    }
}
