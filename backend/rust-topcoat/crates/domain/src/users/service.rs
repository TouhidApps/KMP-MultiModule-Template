use std::sync::Arc;

use app_core::{
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use uuid::Uuid;

use super::permissions::MANAGE;
use super::{
    model::{AppUser, UserFilter, UserStats, UserStatus},
    repository::UserRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

pub struct UsersService {
    users: Arc<dyn UserRepository>,
    audit: Arc<AuditService>,
}

impl UsersService {
    pub fn new(users: Arc<dyn UserRepository>, audit: Arc<AuditService>) -> Self {
        Self { users, audit }
    }

    pub async fn list(&self, filter: &UserFilter, page: &PageRequest) -> AppResult<Page<AppUser>> {
        self.users.list(filter, page).await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<AppUser> {
        self.users.find(id).await?.ok_or(AppError::NotFound)
    }

    pub async fn stats(&self) -> AppResult<UserStats> {
        self.users.stats().await
    }

    pub async fn suspend(&self, actor: &Actor, id: Uuid) -> AppResult<AppUser> {
        self.change_status(actor, id, UserStatus::Suspended, AuditAction::UserSuspended)
            .await
    }

    pub async fn reactivate(&self, actor: &Actor, id: Uuid) -> AppResult<AppUser> {
        self.change_status(actor, id, UserStatus::Active, AuditAction::UserReactivated)
            .await
    }

    async fn change_status(
        &self,
        actor: &Actor,
        id: Uuid,
        status: UserStatus,
        action: AuditAction,
    ) -> AppResult<AppUser> {
        actor.require(MANAGE)?;
        let user = self.get(id).await?;
        if user.status == status {
            return Ok(user);
        }
        if !self.users.set_status(id, status).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(actor, action, Some(format!("user:{id}")))
            .await?;
        Ok(AppUser { status, ..user })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audit::AuditFilter, shared::PermissionSet, testing::InMemory};

    fn actor(permissions: PermissionSet) -> Actor {
        Actor {
            admin_id: Uuid::now_v7(),
            email: "owner@example.com".into(),
            role_name: "Test".into(),
            permissions,
        }
    }

    #[tokio::test]
    async fn suspends_a_user_and_writes_an_audit_entry() {
        let fakes = InMemory::new();
        let user = fakes.add_user("ada@example.com", Some("Ada"));
        let service = fakes.users_service();

        let updated = service
            .suspend(&actor(PermissionSet::All), user.id)
            .await
            .unwrap();

        assert_eq!(updated.status, UserStatus::Suspended);
        assert_eq!(
            service.get(user.id).await.unwrap().status,
            UserStatus::Suspended
        );
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::UserSuspended);
        assert_eq!(
            log.items[0].target.as_deref(),
            Some(format!("user:{}", user.id).as_str())
        );
    }

    #[tokio::test]
    async fn viewers_cannot_change_users() {
        let fakes = InMemory::new();
        let user = fakes.add_user("ada@example.com", None);

        let error = fakes
            .users_service()
            .suspend(&actor(PermissionSet::from_keys(["users.view"])), user.id)
            .await
            .unwrap_err();

        assert_eq!(error.code(), "forbidden");
    }

    #[tokio::test]
    async fn unknown_user_is_not_found() {
        let fakes = InMemory::new();
        let error = fakes
            .users_service()
            .reactivate(&actor(PermissionSet::All), Uuid::now_v7())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "not_found");
    }

    #[tokio::test]
    async fn search_matches_email_or_name_and_paginates() {
        let fakes = InMemory::new();
        for index in 0..5 {
            fakes.add_user(&format!("user{index}@example.com"), None);
        }
        fakes.add_user("grace@navy.mil", Some("Grace Hopper"));
        let service = fakes.users_service();

        let by_name = service
            .list(
                &UserFilter::new(Some("hopper"), None),
                &PageRequest::default(),
            )
            .await
            .unwrap();
        assert_eq!(by_name.items.len(), 1);

        let first = service
            .list(
                &UserFilter::new(Some("example.com"), None),
                &PageRequest::first(3),
            )
            .await
            .unwrap();
        assert_eq!(first.items.len(), 3);
        let next = PageRequest::from_query(Some(3), first.next_cursor.as_deref()).unwrap();
        let second = service
            .list(&UserFilter::new(Some("example.com"), None), &next)
            .await
            .unwrap();
        assert_eq!(second.items.len(), 2);
        assert_eq!(second.next_cursor, None);
    }
}
