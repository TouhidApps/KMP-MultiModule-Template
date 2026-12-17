use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::Locales,
};

use super::{
    model::{Landing, LandingContent},
    permissions::MANAGE,
    repository::LandingRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// Returned as `Conflict` when someone else saved after the admin opened the
/// form.
pub const EDITED_ELSEWHERE: &str = "Someone else saved the landing page while you were editing. Copy your changes, reload and try again.";

pub struct LandingService {
    repository: Arc<dyn LandingRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
    app_name: String,
}

impl LandingService {
    pub fn new(
        repository: Arc<dyn LandingRepository>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
        locales: Locales,
        app_name: String,
    ) -> Self {
        Self {
            repository,
            audit,
            clock,
            locales,
            app_name,
        }
    }

    fn built_in(&self) -> LandingContent {
        LandingContent::built_in(&self.app_name, &self.locales)
    }

    /// What the website shows: the stored content, with the built-in text
    /// where it is empty.
    pub async fn current(&self) -> AppResult<Landing> {
        let stored = self.repository.get().await?;
        Ok(match stored {
            Some(landing) => Landing {
                content: self.filled(landing.content),
                ..landing
            },
            None => Landing {
                content: self.built_in(),
                revision: 0,
                updated_at: None,
            },
        })
    }

    /// `content` with the built-in text where it is empty, as it will show.
    #[must_use]
    pub fn filled(&self, content: LandingContent) -> LandingContent {
        content.or(self.built_in())
    }

    /// Saves `content` over the landing page as it was at `revision`.
    pub async fn save(
        &self,
        actor: &Actor,
        revision: u32,
        content: LandingContent,
    ) -> AppResult<Landing> {
        actor.require(MANAGE)?;
        let content = content.validate(&self.locales)?;
        let landing = Landing {
            content: content.without(self.built_in()),
            revision: revision
                .checked_add(1)
                .ok_or_else(|| AppError::Conflict(EDITED_ELSEWHERE.into()))?,
            updated_at: Some(self.clock.now()),
        };
        if !self.repository.save(&landing, actor.admin_id).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.audit
            .record(actor, AuditAction::LandingUpdated, None)
            .await?;
        Ok(Landing {
            content: self.filled(landing.content),
            ..landing
        })
    }
}

#[cfg(test)]
mod tests {
    use app_core::{locale::Localized, pagination::PageRequest};

    use super::*;
    use crate::{access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, testing::InMemory};

    fn title(text: &str) -> LandingContent {
        LandingContent {
            hero_title: Localized::new().with("en", text),
            ..LandingContent::default()
        }
    }

    #[tokio::test]
    async fn a_new_project_shows_the_built_in_page() {
        let fakes = InMemory::new();

        let landing = fakes.landing_service().current().await.unwrap();

        assert_eq!(landing.revision, 0);
        assert!(landing.content.hero_title.exact("en").is_some());
        assert_eq!(landing.content.features.len(), 6);
    }

    #[tokio::test]
    async fn a_save_shows_is_audited_and_keeps_the_rest_built_in() {
        let fakes = InMemory::new();
        let service = fakes.landing_service();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        let opened = service.current().await.unwrap().content;

        let saved = service
            .save(
                &owner,
                0,
                LandingContent {
                    hero_title: Localized::new().with("en", "Ours"),
                    ..opened.clone()
                },
            )
            .await
            .unwrap();

        assert_eq!(saved.revision, 1);
        assert_eq!(service.current().await.unwrap(), saved);
        assert_eq!(saved.content.hero_title.exact("en"), Some("Ours"));
        assert_eq!(saved.content.closing_text, opened.closing_text);
        let stored = fakes.landing.get().await.unwrap().unwrap();
        assert_eq!(stored.content, title("Ours"), "only what was changed");
        let audit = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap();
        assert_eq!(audit.items[0].action, AuditAction::LandingUpdated);
    }

    #[tokio::test]
    async fn a_save_from_an_old_revision_is_refused() {
        let fakes = InMemory::new();
        let service = fakes.landing_service();
        let owner = fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor();
        service.save(&owner, 0, title("First")).await.unwrap();

        for revision in [0, 5, u32::MAX] {
            let stale = service.save(&owner, revision, title("Lost")).await;
            assert!(
                matches!(stale, Err(AppError::Conflict(message)) if message == EDITED_ELSEWHERE)
            );
        }

        let shown = service.current().await.unwrap().content;
        assert_eq!(shown.hero_title.exact("en"), Some("First"));
    }

    #[tokio::test]
    async fn viewers_cannot_save() {
        let fakes = InMemory::new();
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();

        let refused = fakes.landing_service().save(&viewer, 0, title("No")).await;

        assert!(matches!(refused, Err(AppError::Forbidden)));
    }
}
