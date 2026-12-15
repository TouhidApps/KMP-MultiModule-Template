use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::Locales,
};
use uuid::Uuid;

use super::{
    model::{MAX_PAGES, Page, PageInput, PageSummary},
    permissions::MANAGE,
    repository::PageRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// Returned as `Conflict` when the page was saved by someone else after the
/// admin opened it.
pub const EDITED_ELSEWHERE: &str =
    "Someone else saved this page while you were editing. Copy your changes, reload and try again.";

pub struct PagesService {
    repository: Arc<dyn PageRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
}

impl PagesService {
    pub fn new(
        repository: Arc<dyn PageRepository>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
        locales: Locales,
    ) -> Self {
        Self {
            repository,
            audit,
            clock,
            locales,
        }
    }

    /// The languages pages are written in.
    #[must_use]
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    /// Every page, drafts included, by slug.
    pub async fn list(&self) -> AppResult<Vec<PageSummary>> {
        self.repository.list().await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<Page> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// A published page for the website and the app; drafts are `NotFound`.
    pub async fn published(&self, slug: &str) -> AppResult<Page> {
        self.repository
            .by_slug(slug)
            .await?
            .filter(|page| page.published)
            .ok_or(AppError::NotFound)
    }

    pub async fn create(&self, actor: &Actor, input: PageInput) -> AppResult<Page> {
        actor.require(MANAGE)?;
        let input = input.validate(&self.locales)?;
        if self.repository.count().await? >= MAX_PAGES {
            return Err(AppError::Conflict(format!(
                "There are already {MAX_PAGES} pages. Delete one you no longer need first."
            )));
        }
        self.ensure_slug_free(&input.slug, None).await?;
        let now = self.clock.now();
        let page = Page {
            id: Uuid::now_v7(),
            slug: input.slug,
            title: input.title,
            description: input.description,
            body: input.body,
            published: input.published,
            revision: 1,
            created_at: now,
            updated_at: now,
            updated_by: Some(actor.admin_id),
        };
        self.repository.insert(&page).await?;
        self.audit
            .record(actor, AuditAction::PageCreated, Some(target(&page)))
            .await?;
        Ok(page)
    }

    /// Saves `input` over the page as it was at `revision`.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: PageInput,
    ) -> AppResult<Page> {
        actor.require(MANAGE)?;
        let input = input.validate(&self.locales)?;
        let current = self.get(id).await?;
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        if input.slug != current.slug {
            self.ensure_slug_free(&input.slug, Some(id)).await?;
        }
        let page = Page {
            slug: input.slug,
            title: input.title,
            description: input.description,
            body: input.body,
            published: input.published,
            revision: revision + 1,
            updated_at: self.clock.now(),
            updated_by: Some(actor.admin_id),
            ..current.clone()
        };
        if !self.repository.update(&page).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let mut what = target(&page);
        if page.slug != current.slug {
            what = format!("page:{} → {what}", current.slug);
        }
        self.audit
            .record(actor, AuditAction::PageUpdated, Some(what))
            .await?;
        Ok(page)
    }

    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let page = self.get(id).await?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(
                actor,
                AuditAction::PageDeleted,
                Some(format!("page:{}", page.slug)),
            )
            .await?;
        Ok(())
    }

    async fn ensure_slug_free(&self, slug: &str, except: Option<Uuid>) -> AppResult<()> {
        match self.repository.by_slug(slug).await? {
            Some(other) if Some(other.id) != except => {
                Err(AppError::field("slug", "Another page uses this address."))
            }
            _ => Ok(()),
        }
    }
}

/// `page:about (published)` for the audit log.
fn target(page: &Page) -> String {
    let state = if page.published { "published" } else { "draft" };
    format!("page:{} ({state})", page.slug)
}

#[cfg(test)]
mod tests {
    use app_core::{locale::Localized, pagination::PageRequest};
    use chrono::Duration;

    use super::*;
    use crate::{
        access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, pages::PageRepository,
        testing::InMemory,
    };

    fn input(slug: &str) -> PageInput {
        PageInput {
            slug: slug.into(),
            title: Localized::new().with("en", "About us"),
            description: Localized::new().with("en", "Who makes the app."),
            body: Localized::new().with("en", "## Who we are\n\nA small team."),
            published: false,
        }
    }

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor()
    }

    async fn audit_targets(fakes: &InMemory) -> Vec<(AuditAction, String)> {
        fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap()
            .items
            .into_iter()
            .rev()
            .map(|entry| (entry.action, entry.target.unwrap_or_default()))
            .collect()
    }

    #[tokio::test]
    async fn drafts_are_hidden_until_published() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.pages_service();

        let draft = service.create(&owner, input("about")).await.unwrap();
        let hidden = service.published("about").await;
        let published = service
            .update(
                &owner,
                draft.id,
                draft.revision,
                PageInput {
                    published: true,
                    ..input("about")
                },
            )
            .await
            .unwrap();

        assert_eq!(hidden.unwrap_err().code(), "not_found");
        assert_eq!(published.revision, 2);
        assert_eq!(service.published("about").await.unwrap(), published);
        assert_eq!(
            audit_targets(&fakes).await,
            [
                (AuditAction::PageCreated, "page:about (draft)".into()),
                (AuditAction::PageUpdated, "page:about (published)".into()),
            ]
        );
    }

    #[tokio::test]
    async fn a_save_based_on_an_old_revision_is_refused() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.pages_service();
        let page = service.create(&owner, input("about")).await.unwrap();
        service
            .update(&owner, page.id, page.revision, input("about"))
            .await
            .unwrap();

        let stale = service
            .update(&owner, page.id, page.revision, input("about-us"))
            .await;

        assert!(
            matches!(stale.unwrap_err(), AppError::Conflict(message) if message == EDITED_ELSEWHERE)
        );
        assert_eq!(service.get(page.id).await.unwrap().slug, "about");
    }

    #[tokio::test]
    async fn slugs_are_unique_and_renames_are_audited() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.pages_service();
        service.create(&owner, input("about")).await.unwrap();
        let help = service.create(&owner, input("help")).await.unwrap();
        fakes.clock.advance(Duration::minutes(5));

        let taken = service.create(&owner, input("about")).await;
        let renamed_onto = service
            .update(&owner, help.id, help.revision, input("about"))
            .await;
        let renamed = service
            .update(&owner, help.id, help.revision, input("support"))
            .await
            .unwrap();

        for result in [taken, renamed_onto] {
            let AppError::Validation(fields) = result.unwrap_err() else {
                panic!("expected a field error");
            };
            assert_eq!(fields["slug"], ["Another page uses this address."]);
        }
        assert_eq!(renamed.updated_at, fakes.clock.now());
        assert_eq!(
            audit_targets(&fakes).await.last().unwrap().1,
            "page:help → page:support (draft)"
        );
    }

    #[tokio::test]
    async fn changes_need_the_manage_permission() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let service = fakes.pages_service();
        let page = service.create(&owner, input("about")).await.unwrap();

        let created = service.create(&viewer, input("help")).await;
        let updated = service.update(&viewer, page.id, 1, input("about")).await;
        let deleted = service.delete(&viewer, page.id).await;

        for result in [created.map(|_| ()), updated.map(|_| ()), deleted] {
            assert_eq!(result.unwrap_err().code(), "forbidden");
        }
        assert_eq!(service.list().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn deleting_removes_the_page_and_audits() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        let service = fakes.pages_service();
        let page = service.create(&owner, input("about")).await.unwrap();

        service.delete(&owner, page.id).await.unwrap();

        assert_eq!(service.get(page.id).await.unwrap_err().code(), "not_found");
        assert_eq!(
            audit_targets(&fakes).await.last().unwrap(),
            &(AuditAction::PageDeleted, "page:about".into())
        );
    }

    #[tokio::test]
    async fn the_number_of_pages_is_capped() {
        let fakes = InMemory::new();
        let owner = owner(&fakes).await;
        for index in 0..MAX_PAGES {
            fakes
                .pages_service()
                .create(&owner, input(&format!("page-{index}")))
                .await
                .unwrap();
        }

        let one_more = fakes.pages_service().create(&owner, input("extra")).await;

        assert_eq!(one_more.unwrap_err().code(), "conflict");
        assert_eq!(fakes.pages.count().await.unwrap(), MAX_PAGES);
    }
}
