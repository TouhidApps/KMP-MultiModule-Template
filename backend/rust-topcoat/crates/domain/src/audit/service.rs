use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::AppResult,
    pagination::{Page, PageRequest},
};
use uuid::Uuid;

use super::{
    model::{AuditAction, AuditEntry, AuditFilter},
    repository::AuditRepository,
};
use crate::shared::Actor;

pub struct AuditService {
    repository: Arc<dyn AuditRepository>,
    clock: Arc<dyn Clock>,
}

impl AuditService {
    pub fn new(repository: Arc<dyn AuditRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repository, clock }
    }

    pub async fn record(
        &self,
        actor: &Actor,
        action: AuditAction,
        target: Option<String>,
    ) -> AppResult<AuditEntry> {
        let entry = AuditEntry {
            id: Uuid::now_v7(),
            actor_admin_id: actor.admin_id,
            actor_email: actor.email.clone(),
            action,
            target,
            created_at: self.clock.now(),
        };
        self.repository.insert(&entry).await?;
        Ok(entry)
    }

    pub async fn list(
        &self,
        filter: &AuditFilter,
        page: &PageRequest,
    ) -> AppResult<Page<AuditEntry>> {
        self.repository.list(filter, page).await
    }

    pub async fn recent(&self, limit: u32) -> AppResult<Vec<AuditEntry>> {
        let page = self
            .repository
            .list(&AuditFilter::default(), &PageRequest::first(limit))
            .await?;
        Ok(page.items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{shared::PermissionSet, testing::InMemory};

    fn actor() -> Actor {
        Actor {
            admin_id: Uuid::now_v7(),
            email: "owner@example.com".into(),
            role_name: "Owner".into(),
            permissions: PermissionSet::All,
        }
    }

    #[tokio::test]
    async fn records_and_lists_newest_first() {
        let fakes = InMemory::new();
        let service = fakes.audit_service();
        let actor = actor();

        service
            .record(&actor, AuditAction::AdminSignedIn, None)
            .await
            .unwrap();
        fakes.clock.advance(chrono::Duration::seconds(1));
        service
            .record(&actor, AuditAction::UserSuspended, Some("user:1".into()))
            .await
            .unwrap();

        let recent = service.recent(10).await.unwrap();
        let actions: Vec<_> = recent.iter().map(|entry| entry.action).collect();
        assert_eq!(
            actions,
            [AuditAction::UserSuspended, AuditAction::AdminSignedIn]
        );
        assert_eq!(recent[0].actor_email, "owner@example.com");
    }

    #[tokio::test]
    async fn filters_by_action() {
        let fakes = InMemory::new();
        let service = fakes.audit_service();
        let actor = actor();
        service
            .record(&actor, AuditAction::AdminSignedIn, None)
            .await
            .unwrap();
        service
            .record(&actor, AuditAction::AdminSignedOut, None)
            .await
            .unwrap();

        let filter = AuditFilter {
            action: Some(AuditAction::AdminSignedOut),
        };
        let page = service
            .list(&filter, &PageRequest::default())
            .await
            .unwrap();

        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].action, AuditAction::AdminSignedOut);
    }
}
