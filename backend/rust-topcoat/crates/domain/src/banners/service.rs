use std::{cmp::Reverse, sync::Arc};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    locale::Locales,
    pagination::{Page, PageRequest},
};
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use super::{
    model::{Banner, BannerFilter, BannerInput, BannerStatus, MAX_LIVE, Placement, ValidBanner},
    permissions::MANAGE,
    repository::BannerRepository,
};
use crate::{
    app_status::Platform,
    audit::{AuditAction, AuditService},
    shared::Actor,
};

/// Returned as `Conflict` when the banner was saved by someone else after
/// the admin opened it.
pub const EDITED_ELSEWHERE: &str = "Someone else saved this banner while you were editing. Copy your changes, reload and try again.";

/// Returned as `Conflict` when "End now" is used on a banner that is not live.
pub const NOT_LIVE: &str = "Only a live banner can be ended. Untick Shown to hide a scheduled one.";

pub struct BannersService {
    repository: Arc<dyn BannerRepository>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
    locales: Locales,
}

impl BannersService {
    pub fn new(
        repository: Arc<dyn BannerRepository>,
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

    /// The languages banners are written in.
    #[must_use]
    pub fn locales(&self) -> &Locales {
        &self.locales
    }

    #[must_use]
    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// The admin list, newest first.
    pub async fn list(&self, filter: &BannerFilter, page: &PageRequest) -> AppResult<Page<Banner>> {
        self.repository.list(filter, self.now(), page).await
    }

    pub async fn get(&self, id: Uuid) -> AppResult<Banner> {
        self.repository.get(id).await?.ok_or(AppError::NotFound)
    }

    /// What the app on `platform` shows now, in `placement` or in all of
    /// them: by placement, then priority (higher first), then newest start.
    /// At most [`MAX_LIVE`].
    pub async fn live_for(
        &self,
        platform: Option<Platform>,
        placement: Option<Placement>,
    ) -> AppResult<Vec<Banner>> {
        let mut banners = self.repository.live(self.now()).await?;
        banners.retain(|banner| {
            banner.shows_on(platform) && placement.is_none_or(|p| banner.placement == p)
        });
        banners.sort_by_key(|banner| {
            (
                banner.placement,
                Reverse((banner.priority, banner.starts_at, banner.id)),
            )
        });
        banners.truncate(MAX_LIVE);
        Ok(banners)
    }

    /// Counts a tap reported by the app. Only live banners count, so an old
    /// app screen can't add to an ended one. `NotFound` otherwise.
    pub async fn record_click(&self, id: Uuid) -> AppResult<()> {
        if self.repository.add_click(id, self.now()).await? {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    pub async fn create(&self, actor: &Actor, input: BannerInput) -> AppResult<Banner> {
        actor.require(MANAGE)?;
        let now = self.now();
        let valid = input.validate(&self.locales, now)?;
        let banner = apply(
            Banner {
                id: Uuid::now_v7(),
                title: valid.title.clone(),
                image_url: valid.image_url.clone(),
                link: None,
                placement: valid.placement,
                priority: 0,
                platforms: Vec::new(),
                starts_at: now,
                ends_at: None,
                active: true,
                clicks: 0,
                revision: 1,
                created_at: now,
                updated_at: now,
                updated_by: Some(actor.admin_id),
            },
            valid,
        );
        self.repository.insert(&banner).await?;
        self.audit
            .record(
                actor,
                AuditAction::BannerCreated,
                Some(self.target(&banner)),
            )
            .await?;
        Ok(banner)
    }

    /// Saves `input` over the banner as it was at `revision`.
    pub async fn update(
        &self,
        actor: &Actor,
        id: Uuid,
        revision: u32,
        input: BannerInput,
    ) -> AppResult<Banner> {
        actor.require(MANAGE)?;
        let now = self.now();
        let valid = input.validate(&self.locales, now)?;
        let current = self.get(id).await?;
        if current.revision != revision {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        let banner = apply(
            Banner {
                revision: revision + 1,
                updated_at: now,
                updated_by: Some(actor.admin_id),
                ..current
            },
            valid,
        );
        self.save(actor, &banner, AuditAction::BannerUpdated)
            .await?;
        Ok(banner)
    }

    /// Ends a live banner now: it leaves the app at its next check.
    pub async fn end_now(&self, actor: &Actor, id: Uuid) -> AppResult<Banner> {
        actor.require(MANAGE)?;
        let now = self.now();
        let current = self.get(id).await?;
        if current.status(now) != BannerStatus::Live {
            return Err(AppError::Conflict(NOT_LIVE.into()));
        }
        // The end must come after the start, also for a banner that
        // started this very second.
        let banner = Banner {
            starts_at: current.starts_at.min(now - Duration::seconds(1)),
            ends_at: Some(now),
            revision: current.revision + 1,
            updated_at: now,
            updated_by: Some(actor.admin_id),
            ..current
        };
        self.save(actor, &banner, AuditAction::BannerEnded).await?;
        Ok(banner)
    }

    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let banner = self.get(id).await?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        self.audit
            .record(
                actor,
                AuditAction::BannerDeleted,
                Some(self.target(&banner)),
            )
            .await?;
        Ok(())
    }

    async fn save(&self, actor: &Actor, banner: &Banner, action: AuditAction) -> AppResult<()> {
        if !self.repository.update(banner).await? {
            return Err(AppError::Conflict(EDITED_ELSEWHERE.into()));
        }
        self.audit
            .record(actor, action, Some(self.target(banner)))
            .await?;
        Ok(())
    }

    /// `banner:"Pro plan" (home_top, live)` for the audit log.
    fn target(&self, banner: &Banner) -> String {
        let title = banner
            .title
            .get(self.locales.default_locale(), &self.locales);
        format!(
            "banner:\"{title}\" ({}, {})",
            banner.placement,
            banner.status(self.now()).as_str()
        )
    }
}

/// The admin's fields over `banner`; id, clicks and timestamps stay.
fn apply(mut banner: Banner, valid: ValidBanner) -> Banner {
    banner.title = valid.title;
    banner.image_url = valid.image_url;
    banner.link = valid.link;
    banner.placement = valid.placement;
    banner.priority = valid.priority;
    banner.platforms = valid.platforms;
    banner.starts_at = valid.starts_at;
    banner.ends_at = valid.ends_at;
    banner.active = valid.active;
    banner
}

#[cfg(test)]
mod tests {
    use app_core::locale::Localized;

    use super::*;
    use crate::{access::BuiltinRole, audit::AuditFilter, auth::AdminStatus, testing::InMemory};

    fn input(title: &str, placement: Placement, priority: u8) -> BannerInput {
        BannerInput {
            title: Localized::new().with("en", title),
            image_url: Localized::new().with("en", "https://cdn.example.com/a.png"),
            link: String::new(),
            placement,
            priority,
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

    fn titles(banners: &[Banner]) -> Vec<&str> {
        banners
            .iter()
            .map(|banner| banner.title.exact("en").unwrap())
            .collect()
    }

    #[tokio::test]
    async fn the_app_gets_live_banners_by_placement_then_priority() {
        let fakes = InMemory::new();
        let service = fakes.banners_service();
        let owner = owner(&fakes).await;
        let now = fakes.clock.now();
        let cases = [
            input("Top, low", Placement::HomeTop, 10),
            input("More", Placement::More, 90),
            input("Top, high", Placement::HomeTop, 80),
            BannerInput {
                platforms: vec![Platform::Ios],
                ..input("iOS feed", Placement::HomeFeed, 50)
            },
            BannerInput {
                starts_at: Some(now + Duration::hours(1)),
                ..input("Later", Placement::HomeTop, 100)
            },
            BannerInput {
                active: false,
                ..input("Hidden", Placement::HomeTop, 100)
            },
        ];
        for case in cases {
            service.create(&owner, case).await.unwrap();
        }

        let android = service
            .live_for(Some(Platform::Android), None)
            .await
            .unwrap();
        let ios = service.live_for(Some(Platform::Ios), None).await.unwrap();
        let top = service
            .live_for(None, Some(Placement::HomeTop))
            .await
            .unwrap();

        assert_eq!(titles(&android), ["Top, high", "Top, low", "More"]);
        assert_eq!(titles(&ios), ["Top, high", "Top, low", "iOS feed", "More"]);
        assert_eq!(titles(&top), ["Top, high", "Top, low"]);
    }

    #[tokio::test]
    async fn clicks_count_only_while_live_and_survive_edits() {
        let fakes = InMemory::new();
        let service = fakes.banners_service();
        let owner = owner(&fakes).await;
        let banner = service
            .create(&owner, input("Sale", Placement::HomeTop, 0))
            .await
            .unwrap();

        service.record_click(banner.id).await.unwrap();
        service.record_click(banner.id).await.unwrap();
        let edited = service
            .update(
                &owner,
                banner.id,
                1,
                input("Sale, edited", Placement::HomeTop, 5),
            )
            .await
            .unwrap();
        service.end_now(&owner, banner.id).await.unwrap();
        let after_end = service.record_click(banner.id).await;
        let unknown = service.record_click(Uuid::now_v7()).await;

        assert_eq!(edited.clicks, 2, "an edit keeps the count");
        assert_eq!(service.get(banner.id).await.unwrap().clicks, 2);
        assert!(matches!(after_end, Err(AppError::NotFound)));
        assert!(matches!(unknown, Err(AppError::NotFound)));
    }

    #[tokio::test]
    async fn saves_check_the_revision_and_are_audited() {
        let fakes = InMemory::new();
        let service = fakes.banners_service();
        let owner = owner(&fakes).await;
        let banner = service
            .create(&owner, input("Sale", Placement::More, 0))
            .await
            .unwrap();

        service
            .update(&owner, banner.id, 1, input("Sale 2", Placement::More, 0))
            .await
            .unwrap();
        let stale = service
            .update(&owner, banner.id, 1, input("Lost", Placement::More, 0))
            .await;
        let ended = service.end_now(&owner, banner.id).await.unwrap();
        let again = service.end_now(&owner, banner.id).await;

        assert!(matches!(stale, Err(AppError::Conflict(m)) if m == EDITED_ELSEWHERE));
        assert_eq!(ended.status(fakes.clock.now()), BannerStatus::Ended);
        assert!(matches!(again, Err(AppError::Conflict(m)) if m == NOT_LIVE));
        let targets: Vec<String> = fakes
            .audit_service()
            .list(&AuditFilter::default(), &PageRequest::default())
            .await
            .unwrap()
            .items
            .into_iter()
            .filter_map(|entry| entry.target)
            .collect();
        assert!(targets.contains(&"banner:\"Sale 2\" (more, ended)".to_owned()));
    }

    #[tokio::test]
    async fn the_admin_list_filters_by_status_and_placement() {
        let fakes = InMemory::new();
        let service = fakes.banners_service();
        let owner = owner(&fakes).await;
        for case in [
            input("Top", Placement::HomeTop, 0),
            input("More", Placement::More, 0),
            BannerInput {
                active: false,
                ..input("Hidden top", Placement::HomeTop, 0)
            },
        ] {
            service.create(&owner, case).await.unwrap();
        }
        let page = PageRequest::default();
        let list = |status, placement| {
            let filter = BannerFilter { status, placement };
            let service = &service;
            let page = &page;
            async move { service.list(&filter, page).await.unwrap().items }
        };

        let top = list(None, Some(Placement::HomeTop)).await;
        let live_top = list(Some(BannerStatus::Live), Some(Placement::HomeTop)).await;
        let hidden = list(Some(BannerStatus::Hidden), None).await;

        assert_eq!(titles(&top), ["Hidden top", "Top"]);
        assert_eq!(titles(&live_top), ["Top"]);
        assert_eq!(titles(&hidden), ["Hidden top"]);
    }

    #[tokio::test]
    async fn only_managers_change_banners() {
        let fakes = InMemory::new();
        let service = fakes.banners_service();
        let owner = owner(&fakes).await;
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        let banner = service
            .create(&owner, input("Sale", Placement::More, 0))
            .await
            .unwrap();

        let create = service
            .create(&viewer, input("V", Placement::More, 0))
            .await;
        let end = service.end_now(&viewer, banner.id).await;
        let delete = service.delete(&viewer, banner.id).await;
        service.delete(&owner, banner.id).await.unwrap();

        assert!(matches!(create, Err(AppError::Forbidden)));
        assert!(matches!(end, Err(AppError::Forbidden)));
        assert!(matches!(delete, Err(AppError::Forbidden)));
        assert!(matches!(
            service.get(banner.id).await,
            Err(AppError::NotFound)
        ));
    }
}
