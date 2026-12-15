use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::Locales,
    pagination::{Page, PageRequest},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::{
    model::{MAX_LIVE, Notice, NoticeFilter, NoticeInput, NoticeStatus, ValidNotice},
    permissions::MANAGE,
    repository::NoticeRepository,
};
use crate::{
    app_status::Platform,
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// Returned as `Conflict` when the notice was saved by someone else after
/// the admin opened it.
pub const EDITED_ELSEWHERE: &str = "Someone else saved this notice while you were editing. Copy your changes, reload and try again.";

/// Returned as `Conflict` when "End now" is used on a notice that is not live.
pub const NOT_LIVE: &str = "Only a live notice can be ended. Untick Shown to hide a scheduled one.";

pub struct NoticesService {
    repository: Arc<dyn NoticeRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
}

impl NoticesService {
    pub fn new(
        repository: Arc<dyn NoticeRepository>,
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

    /// The languages notices are written in.
    #[must_use]
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    #[must_use]
    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// The admin list, newest first.
    pub async fn list(&self, filter: &NoticeFilter, page: &PageRequest) -> AppResult<Page<Notice>> {
        self.repository.list(filter, self.now(), page).await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<Notice> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// What the app on `platform` shows now: critical first, then warnings,
    /// then info; newest first within each. At most [`MAX_LIVE`].
    pub async fn live_for(&self, platform: Option<Platform>) -> AppResult<Vec<Notice>> {
        let mut notices = self.repository.live(self.now()).await?;
        notices.retain(|notice| notice.shows_on(platform));
        notices.sort_by_key(|notice| {
            std::cmp::Reverse((notice.severity, notice.starts_at, notice.id))
        });
        notices.truncate(MAX_LIVE);
        Ok(notices)
    }

    pub async fn create(&self, actor: &Actor, input: NoticeInput) -> AppResult<Notice> {
        actor.require(MANAGE)?;
        let now = self.now();
        let valid = input.validate(&self.locales, now)?;
        let notice = apply(
            Notice {
                id: Uuid::now_v7(),
                title: valid.title.clone(),
                body: valid.body.clone(),
                image_url: None,
                severity: valid.severity,
                platforms: Vec::new(),
                starts_at: now,
                ends_at: None,
                active: true,
                revision: 1,
                created_at: now,
                updated_at: now,
                updated_by: Some(actor.admin_id),
            },
            valid,
        );
        self.repository.insert(&notice).await?;
        self.audit
            .record(
                actor,
                AuditAction::NoticeCreated,
                Some(self.target(&notice)),
            )
            .await?;
        Ok(notice)
    }

    /// Saves `input` over the notice as it was at `revision`.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: NoticeInput,
    ) -> AppResult<Notice> {
        actor.require(MANAGE)?;
        let now = self.now();
        let valid = input.validate(&self.locales, now)?;
        let current = self.get(id).await?;
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let notice = apply(
            Notice {
                revision: revision + 1,
                updated_at: now,
                updated_by: Some(actor.admin_id),
                ..current
            },
            valid,
        );
        self.save(actor, &notice, AuditAction::NoticeUpdated)
            .await?;
        Ok(notice)
    }

    /// Ends a live notice now: it disappears from the app at its next check.
    pub async fn end_now(&self, actor: &Actor, id: Uuid) -> AppResult<Notice> {
        actor.require(MANAGE)?;
        let now = self.now();
        let current = self.get(id).await?;
        if current.status(now) != NoticeStatus::Live {
            return Err(AppError::Conflict(NOT_LIVE.into()));
        }
        // The end must come after the start, also for a notice that
        // started this very second.
        let notice = Notice {
            starts_at: current.starts_at.min(now - chrono::Duration::seconds(1)),
            ends_at: Some(now),
            revision: current.revision + 1,
            updated_at: now,
            updated_by: Some(actor.admin_id),
            ..current
        };
        self.save(actor, &notice, AuditAction::NoticeEnded).await?;
        Ok(notice)
    }

    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let notice = self.get(id).await?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(
                actor,
                AuditAction::NoticeDeleted,
                Some(self.target(&notice)),
            )
            .await?;
        Ok(())
    }

    async fn save(&self, actor: &Actor, notice: &Notice, action: AuditAction) -> AppResult<()> {
        if !self.repository.update(notice).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.audit
            .record(actor, action, Some(self.target(notice)))
            .await?;
        Ok(())
    }

    /// `notice:"Holiday hours" (warning, scheduled)` for the audit log.
    fn target(&self, notice: &Notice) -> String {
        let title = notice
            .title
            .get(self.locales.default_locale(), &self.locales);
        let mut short: String = title.chars().take(60).collect();
        if short.len() < title.len() {
            short.push('…');
        }
        format!(
            "notice:\"{short}\" ({}, {})",
            notice.severity,
            notice.status(self.now()).as_str()
        )
    }
}

fn apply(mut notice: Notice, valid: ValidNotice) -> Notice {
    notice.title = valid.title;
    notice.body = valid.body;
    notice.image_url = valid.image_url;
    notice.severity = valid.severity;
    notice.platforms = valid.platforms;
    notice.starts_at = valid.starts_at;
    notice.ends_at = valid.ends_at;
    notice.active = valid.active;
    notice
}

#[cfg(test)]
mod tests {
    use app_core::locale::Localized;
    use chrono::Duration;

    use super::*;
    use crate::{
        access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, notices::Severity,
        testing::InMemory,
    };

    fn input(title: &str) -> NoticeInput {
        NoticeInput {
            title: Localized::new().with("en", title),
            body: Localized::new().with("en", "Details."),
            image_url: String::new(),
            severity: Severity::Info,
            platforms: Vec::new(),
            starts_at: None,
            ends_at: None,
            active: true,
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
            .map(|entry| (entry.action, entry.target.unwrap_or_default()))
            .collect()
    }

    fn titles(notices: &[Notice]) -> Vec<&str> {
        notices
            .iter()
            .map(|notice| notice.title.exact("en").unwrap())
            .collect()
    }

    #[tokio::test]
    async fn the_app_gets_live_notices_for_its_platform_most_important_first() {
        let fakes = InMemory::new();
        let service = fakes.notices_service();
        let owner = owner(&fakes).await;
        let now = fakes.clock.now();
        let cases = [
            ("Info", Severity::Info, vec![], None, None, true),
            ("Critical", Severity::Critical, vec![], None, None, true),
            (
                "Android warning",
                Severity::Warning,
                vec![Platform::Android],
                None,
                None,
                true,
            ),
            (
                "Later",
                Severity::Critical,
                vec![],
                Some(now + Duration::hours(1)),
                None,
                true,
            ),
            ("Hidden", Severity::Critical, vec![], None, None, false),
            (
                "Over",
                Severity::Critical,
                vec![],
                Some(now - Duration::hours(2)),
                Some(now - Duration::hours(1)),
                true,
            ),
        ];
        for (title, severity, platforms, starts_at, ends_at, active) in cases {
            service
                .create(
                    &owner,
                    NoticeInput {
                        severity,
                        platforms,
                        starts_at,
                        ends_at,
                        active,
                        ..input(title)
                    },
                )
                .await
                .unwrap();
        }

        let android = service.live_for(Some(Platform::Android)).await.unwrap();
        let ios = service.live_for(Some(Platform::Ios)).await.unwrap();
        let unknown = service.live_for(None).await.unwrap();

        assert_eq!(titles(&android), ["Critical", "Android warning", "Info"]);
        assert_eq!(titles(&ios), ["Critical", "Info"]);
        assert_eq!(titles(&unknown), ["Critical", "Info"]);
    }

    #[tokio::test]
    async fn the_admin_list_filters_by_status() {
        let fakes = InMemory::new();
        let service = fakes.notices_service();
        let owner = owner(&fakes).await;
        let now = fakes.clock.now();
        service.create(&owner, input("Live")).await.unwrap();
        service
            .create(
                &owner,
                NoticeInput {
                    starts_at: Some(now + Duration::days(1)),
                    ..input("Scheduled")
                },
            )
            .await
            .unwrap();
        service
            .create(
                &owner,
                NoticeInput {
                    active: false,
                    ..input("Hidden")
                },
            )
            .await
            .unwrap();

        let page = PageRequest::default();
        let scheduled = NoticeFilter {
            status: Some(NoticeStatus::Scheduled),
        };
        let all = service.list(&NoticeFilter::default(), &page).await.unwrap();
        let only = service.list(&scheduled, &page).await.unwrap();

        assert_eq!(all.items.len(), 3);
        assert_eq!(titles(&only.items), ["Scheduled"]);
    }

    #[tokio::test]
    async fn saves_check_the_revision_and_end_now_only_ends_live_notices() {
        let fakes = InMemory::new();
        let service = fakes.notices_service();
        let owner = owner(&fakes).await;
        let now = fakes.clock.now();
        let live = service.create(&owner, input("Live")).await.unwrap();
        let scheduled = service
            .create(
                &owner,
                NoticeInput {
                    starts_at: Some(now + Duration::days(1)),
                    ..input("Scheduled")
                },
            )
            .await
            .unwrap();

        let saved = service
            .update(
                &owner,
                live.id,
                1,
                NoticeInput {
                    severity: Severity::Warning,
                    ..input("Live, edited")
                },
            )
            .await
            .unwrap();
        let stale = service.update(&owner, live.id, 1, input("Lost")).await;
        let ended = service.end_now(&owner, live.id).await.unwrap();
        let again = service.end_now(&owner, live.id).await;
        let not_started = service.end_now(&owner, scheduled.id).await;

        assert_eq!(saved.revision, 2);
        assert_eq!(saved.starts_at, now, "an empty start on edit means now");
        assert!(matches!(stale, Err(AppError::Conflict(m)) if m == EDITED_ELSEWHERE));
        assert_eq!(ended.status(now), NoticeStatus::Ended);
        assert!(matches!(again, Err(AppError::Conflict(m)) if m == NOT_LIVE));
        assert!(matches!(not_started, Err(AppError::Conflict(_))));
        assert_eq!(service.live_for(None).await.unwrap(), []);
        let targets = audit_targets(&fakes).await;
        assert!(targets.contains(&(
            AuditAction::NoticeEnded,
            "notice:\"Live, edited\" (warning, ended)".to_owned()
        )));
    }

    #[tokio::test]
    async fn only_managers_change_notices() {
        let fakes = InMemory::new();
        let service = fakes.notices_service();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let notice = service.create(&owner, input("Live")).await.unwrap();

        let create = service.create(&viewer, input("Viewer")).await;
        let end = service.end_now(&viewer, notice.id).await;
        let delete = service.delete(&viewer, notice.id).await;
        service.delete(&owner, notice.id).await.unwrap();

        assert!(matches!(create, Err(AppError::Forbidden)));
        assert!(matches!(end, Err(AppError::Forbidden)));
        assert!(matches!(delete, Err(AppError::Forbidden)));
        assert!(matches!(
            service.get(notice.id).await,
            Err(AppError::NotFound)
        ));
    }
}
