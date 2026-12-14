use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use uuid::Uuid;

use crate::{
    audit::AuditAction,
    auth::{Admin, AdminStatus, AuthDeps, emails},
    shared::Actor,
};

pub struct AdminsService {
    deps: AuthDeps,
}

impl AdminsService {
    #[must_use]
    pub fn new(deps: AuthDeps) -> Self {
        Self { deps }
    }

    pub async fn list(&self, page: &PageRequest) -> AppResult<Page<Admin>> {
        self.deps.admins.list(page).await
    }

    pub async fn pending_count(&self) -> AppResult<u64> {
        self.deps
            .admins
            .count_with_status(AdminStatus::Pending)
            .await
    }

    /// Lets a registered account sign in, and tells its owner by email.
    pub async fn approve(&self, actor: &Actor, id: Uuid) -> AppResult<Admin> {
        let admin = self
            .change_status(actor, id, AdminStatus::Pending, AdminStatus::Active)
            .await?;
        self.deps
            .audit
            .record(
                actor,
                AuditAction::AdminApproved,
                Some(admin.email.as_str().to_owned()),
            )
            .await?;
        self.deps
            .mailer
            .send(emails::account_approved(
                &self.deps.site,
                admin.email.as_str(),
            ))
            .await?;
        Ok(admin)
    }

    /// Blocks sign-in and ends the admin's sessions at once.
    pub async fn disable(&self, actor: &Actor, id: Uuid) -> AppResult<Admin> {
        if actor.admin_id == id {
            return Err(AppError::Conflict(
                "You cannot disable your own account.".into(),
            ));
        }
        let admin = self
            .change_status(actor, id, AdminStatus::Active, AdminStatus::Disabled)
            .await?;
        self.deps.sessions.delete_for_admin(id).await?;
        self.deps
            .audit
            .record(
                actor,
                AuditAction::AdminDisabled,
                Some(admin.email.as_str().to_owned()),
            )
            .await?;
        Ok(admin)
    }

    pub async fn enable(&self, actor: &Actor, id: Uuid) -> AppResult<Admin> {
        let admin = self
            .change_status(actor, id, AdminStatus::Disabled, AdminStatus::Active)
            .await?;
        self.deps
            .audit
            .record(
                actor,
                AuditAction::AdminEnabled,
                Some(admin.email.as_str().to_owned()),
            )
            .await?;
        Ok(admin)
    }

    async fn change_status(
        &self,
        actor: &Actor,
        id: Uuid,
        from: AdminStatus,
        to: AdminStatus,
    ) -> AppResult<Admin> {
        actor.require_write()?;
        let mut admin = self.deps.admins.find(id).await?.ok_or(AppError::NotFound)?;
        if admin.status != from {
            return Err(AppError::Conflict(format!(
                "This account is {}.",
                admin.status.label().to_lowercase()
            )));
        }
        if !self.deps.admins.set_status(id, to).await? {
            return Err(AppError::NotFound);
        }
        admin.status = to;
        Ok(admin)
    }
}

#[cfg(test)]
mod tests {
    use app_core::clock::Clock;
    use chrono::Duration;

    use crate::{
        auth::{AdminStatus, SessionKey},
        shared::AdminRole,
        testing::InMemory,
    };

    #[tokio::test]
    async fn approving_activates_and_emails_the_owner() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await;
        let new = fakes
            .add_admin("new@example.com", AdminStatus::Pending)
            .await;
        let service = fakes.admins_service();
        assert_eq!(service.pending_count().await.unwrap(), 1);

        let approved = service.approve(&owner.actor(), new.id).await.unwrap();

        assert_eq!(approved.status, AdminStatus::Active);
        assert_eq!(service.pending_count().await.unwrap(), 0);
        assert_eq!(fakes.mailer.sent()[0].to, "new@example.com");
    }

    #[tokio::test]
    async fn disabling_ends_sessions_but_not_your_own_account() {
        let fakes = InMemory::new();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await;
        let other = fakes
            .add_admin("other@example.com", AdminStatus::Active)
            .await;
        let auth = fakes.auth_service();
        let key = SessionKey([3; 32]);
        auth.open_session(&other, key, fakes.clock.now() + Duration::hours(1))
            .await
            .unwrap();
        let service = fakes.admins_service();

        service.disable(&owner.actor(), other.id).await.unwrap();

        assert_eq!(auth.admin_for_session(&key).await.unwrap(), None);
        let own = service.disable(&owner.actor(), owner.id).await;
        assert_eq!(own.unwrap_err().code(), "conflict");
        service.enable(&owner.actor(), other.id).await.unwrap();
    }

    #[tokio::test]
    async fn viewers_cannot_manage_admins() {
        let fakes = InMemory::new();
        let mut viewer = fakes
            .add_admin("viewer@example.com", AdminStatus::Active)
            .await;
        viewer.role = AdminRole::Viewer;
        let new = fakes
            .add_admin("new@example.com", AdminStatus::Pending)
            .await;

        let result = fakes
            .admins_service()
            .approve(&viewer.actor(), new.id)
            .await;
        assert_eq!(result.unwrap_err().code(), "forbidden");
    }
}
