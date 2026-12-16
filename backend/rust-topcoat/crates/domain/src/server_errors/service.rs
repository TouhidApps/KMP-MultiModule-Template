use std::{collections::BTreeMap, sync::Arc};

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use chrono::{DateTime, Days, Duration, NaiveDate, NaiveTime, Utc};
use uuid::Uuid;

use super::{
    model::{
        CapturedError, ServerErrorFilter, ServerErrorGroup, ServerErrorReport, ServerErrorSample,
        ServerErrorTotals,
    },
    permissions::{MANAGE, VIEW},
    repository::ServerErrorRepository,
    settings::KEEP_DAYS,
};
use crate::{
    audit::{AuditAction, AuditService},
    settings::SettingsService,
    shared::{Actor, ErrorStatus, hour_of},
};

/// More different errors than this are not stored.
const MAX_GROUPS: u32 = 2_000;
/// Days in the chart of one error.
pub const CHART_DAYS: u64 = 14;
/// Characters of the message in the audit log.
const AUDIT_TITLE_CHARS: usize = 100;

/// One error with everything its admin page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerErrorDetails {
    pub group: ServerErrorGroup,
    pub samples: Vec<ServerErrorSample>,
    /// The last [`CHART_DAYS`] days, oldest first, days without errors too.
    pub days: Vec<(NaiveDate, u64)>,
}

pub struct ServerErrorsService {
    repository: Arc<dyn ServerErrorRepository>,
    settings: Arc<SettingsService>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
}

impl ServerErrorsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn ServerErrorRepository>,
        settings: Arc<SettingsService>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            settings,
            audit,
            clock,
        }
    }

    /// Saves what the log captured. Reports of the same error are written
    /// together, so a burst costs one write.
    ///
    /// Must not log at `error` level, here or below: that would be captured
    /// and saved again.
    pub async fn record(&self, errors: Vec<CapturedError>) -> AppResult<()> {
        let mut groups: BTreeMap<[u8; 32], Vec<ServerErrorReport>> = BTreeMap::new();
        for report in errors.into_iter().map(CapturedError::clean) {
            groups.entry(report.fingerprint).or_default().push(report);
        }
        for reports in groups.values() {
            if !self.repository.record(reports, MAX_GROUPS).await? {
                tracing::warn!(
                    MAX_GROUPS,
                    "too many different server errors; a new one was not stored"
                );
            }
        }
        Ok(())
    }

    /// Full hours, so it covers 24 to 25 hours.
    fn day_ago(&self) -> DateTime<Utc> {
        hour_of(self.clock.now() - Duration::hours(24))
    }

    pub async fn list(
        &self,
        actor: &Actor,
        filter: &ServerErrorFilter,
        page: &PageRequest,
    ) -> AppResult<Page<ServerErrorGroup>> {
        actor.require(VIEW)?;
        self.repository.list(filter, page, self.day_ago()).await
    }

    /// The last 24 hours, and how many errors have each status.
    pub async fn totals(&self, actor: &Actor) -> AppResult<ServerErrorTotals> {
        actor.require(VIEW)?;
        self.repository.totals(self.day_ago()).await
    }

    pub async fn details(&self, actor: &Actor, id: Uuid) -> AppResult<ServerErrorDetails> {
        actor.require(VIEW)?;
        let group = self.find(id).await?;
        let today = self.clock.now().date_naive();
        let first = today - Days::new(CHART_DAYS - 1);
        let mut days: BTreeMap<NaiveDate, u64> = first
            .iter_days()
            .take_while(|day| *day <= today)
            .map(|day| (day, 0))
            .collect();
        let since = first.and_time(NaiveTime::MIN).and_utc();
        days.extend(self.repository.days(id, since).await?);
        Ok(ServerErrorDetails {
            samples: self.repository.samples(id).await?,
            days: days.into_iter().collect(),
            group,
        })
    }

    async fn find(&self, id: Uuid) -> AppResult<ServerErrorGroup> {
        self.repository
            .get(id, self.day_ago())
            .await?
            .ok_or(AppError::NotFound)
    }

    pub async fn set_status(&self, actor: &Actor, id: Uuid, status: ErrorStatus) -> AppResult<()> {
        actor.require(MANAGE)?;
        let before = self.find(id).await?;
        if before.status == status {
            return Ok(());
        }
        let now = self.clock.now();
        if !self
            .repository
            .set_status(id, status, now, &actor.email)
            .await?
        {
            return Err(AppError::NotFound);
        }
        let target = format!(
            "server_error:{id} {} ({} → {})",
            before.title(AUDIT_TITLE_CHARS),
            before.status.label(),
            status.label()
        );
        self.audit
            .record(actor, AuditAction::ServerErrorStatusChanged, Some(target))
            .await?;
        Ok(())
    }

    /// Deletes the error with its counts and samples. When it happens again
    /// it comes back as a new one.
    pub async fn delete(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(MANAGE)?;
        let group = self.find(id).await?;
        if !self.repository.delete(id).await? {
            return Err(AppError::NotFound);
        }
        let target = format!("server_error:{id} {}", group.title(AUDIT_TITLE_CHARS));
        self.audit
            .record(actor, AuditAction::ServerErrorDeleted, Some(target))
            .await?;
        Ok(())
    }

    /// Deletes what is older than the "Keep errors for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let days = self.settings.snapshot().await?.int(&KEEP_DAYS);
        let cutoff = hour_of(self.clock.now() - Duration::days(days));
        self.repository.delete_before(cutoff).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        access::BuiltinRole, server_errors::MAX_SAMPLES, shared::PermissionSet, testing::InMemory,
    };

    struct Setup {
        fakes: InMemory,
        service: ServerErrorsService,
        admin: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let service = fakes.server_errors_service(Arc::new(fakes.settings_service()));
        let admin = fakes
            .add_admin_with_role("admin@example.com", BuiltinRole::Admin)
            .await
            .actor();
        Setup {
            fakes,
            service,
            admin,
        }
    }

    impl Setup {
        async fn happen(&self, times: usize, error: &str, request: Option<Uuid>) {
            let captured = CapturedError {
                occurred_at: self.fakes.clock.now(),
                error: Some(error.into()),
                request_id: request,
                ..CapturedError::default()
            };
            self.service.record(vec![captured; times]).await.unwrap();
        }

        async fn find(&self, search: &str) -> Vec<ServerErrorGroup> {
            let filter = ServerErrorFilter::default().searching(search);
            let page = PageRequest::from_query(None, None).unwrap();
            let found = self.service.list(&self.admin, &filter, &page).await;
            found.unwrap().items
        }
    }

    #[tokio::test]
    async fn one_bug_is_one_line_with_its_count_samples_and_chart() {
        let setup = setup().await;
        setup.happen(30, "row 1 missing", None).await;
        setup.fakes.clock.advance(Duration::days(2));
        setup.happen(1, "row 2 missing", None).await;
        setup.happen(1, "timeout", None).await;

        let group = setup.find("row").await.remove(0);
        assert_eq!((group.total, group.recent), (31, 1));
        assert_eq!(group.message, "row 2 missing");
        let details = setup.service.details(&setup.admin, group.id).await.unwrap();
        assert_eq!(details.samples.len(), MAX_SAMPLES);
        assert_eq!(details.samples[0].message, "row 2 missing");
        let counts: Vec<u64> = details.days.iter().map(|(_, count)| *count).collect();
        assert_eq!(counts.len() as u64, CHART_DAYS);
        assert_eq!(counts[11..], [30, 0, 1]);
        let totals = setup.service.totals(&setup.admin).await.unwrap();
        assert_eq!((totals.errors, totals.new_groups), (2, 1));
        assert_eq!(totals.by_status, [2, 0, 0]);
    }

    #[tokio::test]
    async fn a_request_id_finds_its_error() {
        let setup = setup().await;
        let id = Uuid::from_u128(42);
        setup.happen(1, "timeout", Some(id)).await;
        setup.happen(1, "other", Some(Uuid::from_u128(1))).await;

        let found = setup.find(&id.to_string()).await;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].message, "timeout");
    }

    #[tokio::test]
    async fn a_resolved_error_opens_when_it_is_back_and_an_ignored_one_stays() {
        let setup = setup().await;
        setup.happen(1, "timeout", None).await;
        let id = setup.find("").await[0].id;
        for (status, then) in [
            (ErrorStatus::Resolved, ErrorStatus::Open),
            (ErrorStatus::Ignored, ErrorStatus::Ignored),
        ] {
            let set = setup.service.set_status(&setup.admin, id, status);
            set.await.unwrap();
            setup.fakes.clock.advance(Duration::minutes(1));
            setup.happen(1, "timeout", None).await;
            assert_eq!(setup.find("").await[0].status, then);
        }
        let audit = setup.fakes.audit_service().recent(5).await.unwrap();
        assert_eq!(audit.len(), 2);
        assert_eq!(audit[0].action, AuditAction::ServerErrorStatusChanged);
    }

    #[tokio::test]
    async fn old_errors_are_deleted() {
        let setup = setup().await;
        setup.happen(1, "old", None).await;
        setup.fakes.clock.advance(Duration::days(31));
        setup.happen(1, "new", None).await;

        assert_eq!(setup.service.delete_old().await.unwrap(), 1);
        assert_eq!(setup.find("").await[0].message, "new");
    }

    #[tokio::test]
    async fn viewers_only_look_and_others_see_nothing() {
        let setup = setup().await;
        setup.happen(1, "timeout", None).await;
        let id = setup.find("").await[0].id;
        let viewer = setup
            .fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();

        let nobody = Actor {
            permissions: PermissionSet::from_keys(["users.view"]),
            ..viewer.clone()
        };

        assert!(setup.service.details(&viewer, id).await.is_ok());
        for refused in [
            setup.service.totals(&nobody).await.map(|_| ()),
            setup.service.details(&nobody, id).await.map(|_| ()),
            setup.service.delete(&viewer, id).await,
        ] {
            assert!(matches!(refused, Err(AppError::Forbidden)));
        }
        setup.service.delete(&setup.admin, id).await.unwrap();
        assert_eq!(setup.find("").await, []);
    }
}
