use std::{fmt::Write, sync::Arc};

use app_core::{
    error::{AppError, AppResult},
    pagination::{MAX_LIMIT, Page, PageRequest},
};
use uuid::Uuid;

use super::permissions::{EXPORT, MANAGE};
use super::{
    model::{AppUser, UserFilter, UserStats, UserStatus},
    repository::UserRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// The most rows one export returns. Larger lists: narrow the filter.
pub const MAX_EXPORT_ROWS: usize = 20_000;

/// The users an export returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserExport {
    pub users: Vec<AppUser>,
    /// `true` when more users matched than [`MAX_EXPORT_ROWS`].
    pub truncated: bool,
}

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

    /// Every user matching `filter`, newest first, up to
    /// [`MAX_EXPORT_ROWS`]. Exports personal data, so it needs its own
    /// permission and is audited.
    pub async fn export(&self, actor: &Actor, filter: &UserFilter) -> AppResult<UserExport> {
        actor.require(EXPORT)?;
        let mut users = Vec::new();
        let mut page = PageRequest::first(MAX_LIMIT);
        let truncated = loop {
            let batch = self.users.list(filter, &page).await?;
            users.extend(batch.items);
            if users.len() > MAX_EXPORT_ROWS {
                users.truncate(MAX_EXPORT_ROWS);
                break true;
            }
            let Some(cursor) = batch.next_cursor else {
                break false;
            };
            page = PageRequest::from_query(Some(MAX_LIMIT), Some(&cursor))?;
        };
        let mut target = format!("{} users", users.len());
        if let Some(search) = &filter.search {
            let _ = write!(target, ", search \"{search}\"");
        }
        if let Some(status) = filter.status {
            let _ = write!(target, ", status {status}");
        }
        self.audit
            .record(actor, AuditAction::UsersExported, Some(target))
            .await?;
        Ok(UserExport { users, truncated })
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
    async fn exports_every_matching_user_across_pages_and_audits_it() {
        let fakes = InMemory::new();
        for index in 0..250 {
            fakes.add_user(&format!("user{index}@example.com"), None);
        }
        fakes.add_user("ada@lovelace.test", Some("Ada"));
        let service = fakes.users_service();

        let all = service
            .export(&actor(PermissionSet::All), &UserFilter::default())
            .await
            .unwrap();
        let ada = service
            .export(
                &actor(PermissionSet::All),
                &UserFilter::new(Some("lovelace"), Some(UserStatus::Active)),
            )
            .await
            .unwrap();

        assert_eq!(all.users.len(), 251, "more than one page");
        assert!(!all.truncated);
        assert_eq!(all.users[0].email, "ada@lovelace.test", "newest first");
        assert_eq!(ada.users.len(), 1);
        let log = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(log.items[0].action, AuditAction::UsersExported);
        assert_eq!(
            log.items[0].target.as_deref(),
            Some("1 users, search \"lovelace\", status active")
        );
    }

    #[tokio::test]
    async fn exporting_needs_its_own_permission() {
        let fakes = InMemory::new();

        let error = fakes
            .users_service()
            .export(
                &actor(PermissionSet::from_keys(["users.view", "users.manage"])),
                &UserFilter::default(),
            )
            .await
            .unwrap_err();

        assert_eq!(error.code(), "forbidden");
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
