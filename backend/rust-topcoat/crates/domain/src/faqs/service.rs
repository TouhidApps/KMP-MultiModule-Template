use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::Locales,
};
use uuid::Uuid;

use super::{
    import::{ImportMode, ImportPreview, preview},
    model::{Faq, FaqInput, MAX_FAQS, Move},
    permissions::MANAGE,
    repository::FaqRepository,
};
use crate::{
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// Returned as `Conflict` when the FAQ was saved by someone else after the
/// admin opened it.
pub const EDITED_ELSEWHERE: &str =
    "Someone else saved this FAQ while you were editing. Copy your changes, reload and try again.";

pub struct FaqsService {
    repository: Arc<dyn FaqRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
}

impl FaqsService {
    pub fn new(
        repository: Arc<dyn FaqRepository>,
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

    /// The languages FAQs are written in.
    #[must_use]
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    /// Every FAQ in order, hidden ones included.
    pub async fn list(&self) -> AppResult<Vec<Faq>> {
        self.repository.list().await
    }

    /// The FAQs the website and the app show, in order.
    pub async fn active(&self) -> AppResult<Vec<Faq>> {
        let mut faqs = self.repository.list().await?;
        faqs.retain(|faq| faq.active);
        Ok(faqs)
    }

    pub async fn get(&self, id: Uuid) -> AppResult<Faq> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// Adds a FAQ at the end of the list.
    pub async fn create(&self, actor: &Actor, input: FaqInput) -> AppResult<Faq> {
        actor.require(MANAGE)?;
        let input = input.validate(&self.locales)?;
        let faqs = self.repository.list().await?;
        if faqs.len() >= MAX_FAQS as usize {
            return Err(AppError::Conflict(format!(
                "There are already {MAX_FAQS} FAQs. Delete one you no longer need first."
            )));
        }
        let now = self.clock.now();
        let faq = Faq {
            id: Uuid::now_v7(),
            question: input.question,
            answer: input.answer,
            active: input.active,
            position: next_position(&faqs),
            revision: 1,
            created_at: now,
            updated_at: now,
            updated_by: Some(actor.admin_id),
        };
        self.repository.insert(&faq).await?;
        self.audit
            .record(actor, AuditAction::FaqCreated, Some(self.target(&faq)))
            .await?;
        Ok(faq)
    }

    /// Saves `input` over the FAQ as it was at `revision`.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: FaqInput,
    ) -> AppResult<Faq> {
        actor.require(MANAGE)?;
        let input = input.validate(&self.locales)?;
        let current = self.get(id).await?;
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let faq = Faq {
            question: input.question,
            answer: input.answer,
            active: input.active,
            revision: revision + 1,
            updated_at: self.clock.now(),
            updated_by: Some(actor.admin_id),
            ..current
        };
        if !self.repository.update(&faq).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.audit
            .record(actor, AuditAction::FaqUpdated, Some(self.target(&faq)))
            .await?;
        Ok(faq)
    }

    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let faq = self.get(id).await?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(actor, AuditAction::FaqDeleted, Some(self.target(&faq)))
            .await?;
        Ok(())
    }

    /// Swaps the FAQ with its neighbour; nothing happens at either end.
    /// Positions are renumbered 1, 2, 3… on the way.
    pub async fn move_faq(&self, actor: &Actor, id: Uuid, direction: Move) -> AppResult<()> {
        actor.require(MANAGE)?;
        let mut faqs = self.repository.list().await?;
        let index = faqs
            .iter()
            .position(|faq| faq.id == id)
            .ok_or(AppError::NotFound)?;
        let other = match direction {
            Move::Up => index.checked_sub(1),
            Move::Down => Some(index + 1).filter(|next| *next < faqs.len()),
        };
        let Some(other) = other else {
            return Ok(());
        };
        faqs.swap(index, other);
        let changed: Vec<(Uuid, u32)> = faqs
            .iter()
            .zip(1..)
            .filter(|(faq, position)| faq.position != *position)
            .map(|(faq, position)| (faq.id, position))
            .collect();
        self.repository.set_positions(&changed).await?;
        let moved = &faqs[other];
        self.audit
            .record(
                actor,
                AuditAction::FaqMoved,
                Some(format!("{} {}", self.target(moved), direction.as_str())),
            )
            .await?;
        Ok(())
    }

    /// What importing `text` would do. Changes nothing.
    pub async fn preview_import(
        &self,
        actor: &Actor,
        text: &str,
        mode: ImportMode,
    ) -> AppResult<ImportPreview> {
        actor.require(MANAGE)?;
        let existing = self.repository.list().await?;
        Ok(preview(text, mode, &self.locales, &existing))
    }

    /// Imports `text` when its preview is ready; otherwise nothing changes
    /// and the error says to check the preview. Returns the FAQs added.
    pub async fn import(&self, actor: &Actor, text: &str, mode: ImportMode) -> AppResult<usize> {
        let checked = self.preview_import(actor, text, mode).await?;
        if !checked.is_ready() {
            return Err(AppError::field(
                "csv",
                "The file has problems. Preview it, fix them and try again.",
            ));
        }
        let now = self.clock.now();
        let start = match mode {
            ImportMode::Add => next_position(&self.repository.list().await?),
            ImportMode::Replace => 1,
        };
        let faqs: Vec<Faq> = checked
            .rows
            .into_iter()
            .zip(start..)
            .map(|(row, position)| Faq {
                id: Uuid::now_v7(),
                question: row.input.question,
                answer: row.input.answer,
                active: row.input.active,
                position,
                revision: 1,
                created_at: now,
                updated_at: now,
                updated_by: Some(actor.admin_id),
            })
            .collect();
        self.repository
            .import(&faqs, mode == ImportMode::Replace)
            .await?;
        let what = match mode {
            ImportMode::Add => format!("{} FAQs added", faqs.len()),
            ImportMode::Replace => {
                format!("{} FAQs, replacing {}", faqs.len(), checked.existing)
            }
        };
        self.audit
            .record(actor, AuditAction::FaqsImported, Some(what))
            .await?;
        Ok(faqs.len())
    }

    /// `faq:"Is the app free?"` (and `(hidden)`) for the audit log.
    fn target(&self, faq: &Faq) -> String {
        let question = faq
            .question
            .get(self.locales.default_locale(), &self.locales);
        let mut short: String = question.chars().take(60).collect();
        if short.len() < question.len() {
            short.push('…');
        }
        let hidden = if faq.active { "" } else { " (hidden)" };
        format!("faq:\"{short}\"{hidden}")
    }
}

fn next_position(faqs: &[Faq]) -> u32 {
    faqs.iter().map(|faq| faq.position).max().unwrap_or(0) + 1
}

#[cfg(test)]
mod tests {
    use app_core::{locale::Localized, pagination::PageRequest};

    use super::*;
    use crate::{access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, testing::InMemory};

    fn input(question: &str) -> FaqInput {
        FaqInput {
            question: Localized::new().with("en", question),
            answer: Localized::new().with("en", "Yes."),
            active: true,
        }
    }

    async fn owner(fakes: &InMemory) -> Actor {
        fakes
            .add_admin("owner@example.com", AdminStatus::Active)
            .await
            .actor()
    }

    async fn questions(service: &FaqsService) -> Vec<String> {
        service
            .list()
            .await
            .unwrap()
            .iter()
            .map(|faq| faq.question.exact("en").unwrap().to_owned())
            .collect()
    }

    async fn audit_targets(fakes: &InMemory) -> Vec<String> {
        fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap()
            .items
            .into_iter()
            .filter_map(|entry| entry.target)
            .collect()
    }

    #[tokio::test]
    async fn new_faqs_go_to_the_end_and_hidden_ones_stay_off_the_site() {
        let fakes = InMemory::new();
        let service = fakes.faqs_service();
        let owner = owner(&fakes).await;

        service.create(&owner, input("First?")).await.unwrap();
        let hidden = service
            .create(
                &owner,
                FaqInput {
                    active: false,
                    ..input("Second?")
                },
            )
            .await
            .unwrap();

        assert_eq!(hidden.position, 2);
        assert_eq!(questions(&service).await, ["First?", "Second?"]);
        assert_eq!(service.active().await.unwrap().len(), 1);
        assert!(
            audit_targets(&fakes)
                .await
                .contains(&"faq:\"Second?\" (hidden)".to_owned())
        );
    }

    #[tokio::test]
    async fn a_save_from_an_old_revision_is_refused() {
        let fakes = InMemory::new();
        let service = fakes.faqs_service();
        let owner = owner(&fakes).await;
        let faq = service.create(&owner, input("Free?")).await.unwrap();

        let saved = service
            .update(&owner, faq.id, 1, input("Is it free?"))
            .await
            .unwrap();
        let stale = service.update(&owner, faq.id, 1, input("Lost?")).await;

        assert_eq!(saved.revision, 2);
        assert_eq!(saved.position, faq.position);
        assert!(matches!(stale, Err(AppError::Conflict(m)) if m == EDITED_ELSEWHERE));
    }

    #[tokio::test]
    async fn moving_swaps_neighbours_and_stops_at_the_ends() {
        let fakes = InMemory::new();
        let service = fakes.faqs_service();
        let owner = owner(&fakes).await;
        let mut ids = Vec::new();
        for question in ["A?", "B?", "C?"] {
            ids.push(service.create(&owner, input(question)).await.unwrap().id);
        }

        service.move_faq(&owner, ids[2], Move::Up).await.unwrap();
        service.move_faq(&owner, ids[0], Move::Up).await.unwrap();
        service.move_faq(&owner, ids[1], Move::Down).await.unwrap();

        assert_eq!(questions(&service).await, ["A?", "C?", "B?"]);
        let positions: Vec<u32> = service
            .list()
            .await
            .unwrap()
            .iter()
            .map(|f| f.position)
            .collect();
        assert_eq!(positions, [1, 2, 3]);
        assert!(
            audit_targets(&fakes)
                .await
                .contains(&"faq:\"C?\" up".to_owned())
        );
    }

    #[tokio::test]
    async fn import_adds_after_or_replaces_and_refuses_files_with_problems() {
        let fakes = InMemory::new();
        let service = fakes.faqs_service();
        let owner = owner(&fakes).await;
        service.create(&owner, input("Old?")).await.unwrap();

        let added = service
            .import(&owner, "question,answer\nNew?,Yes.", ImportMode::Add)
            .await
            .unwrap();
        let after_add = questions(&service).await;
        let refused = service
            .import(&owner, "question,answer\n,Yes.", ImportMode::Replace)
            .await;
        let replaced = service
            .import(&owner, "question,answer\nOnly?,Yes.", ImportMode::Replace)
            .await
            .unwrap();

        assert_eq!(added, 1);
        assert_eq!(after_add, ["Old?", "New?"]);
        assert!(matches!(refused, Err(AppError::Validation(f)) if f.contains_key("csv")));
        assert_eq!(replaced, 1);
        assert_eq!(questions(&service).await, ["Only?"]);
        assert!(
            audit_targets(&fakes)
                .await
                .contains(&"1 FAQs, replacing 2".to_owned())
        );
    }

    #[tokio::test]
    async fn the_limit_and_permissions_apply() {
        let fakes = InMemory::new();
        let service = fakes.faqs_service();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let rows = (1..=MAX_FAQS)
            .map(|n| format!("Q{n}?,A"))
            .collect::<Vec<_>>()
            .join("\n");
        service
            .import(&owner, &format!("question,answer\n{rows}"), ImportMode::Add)
            .await
            .unwrap();

        let full = service.create(&owner, input("One more?")).await;
        let forbidden = service.create(&viewer, input("Viewer?")).await;
        let preview = service
            .preview_import(&viewer, "question,answer", ImportMode::Add)
            .await;

        assert!(matches!(full, Err(AppError::Conflict(_))));
        assert!(matches!(forbidden, Err(AppError::Forbidden)));
        assert!(matches!(preview, Err(AppError::Forbidden)));
    }
}
