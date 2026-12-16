use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::{AppError, AppResult},
    pagination::{Page, PageRequest},
};
use chrono::Duration;
use uuid::Uuid;

use super::{
    jobs::BACKUPS_CREATE,
    model::{Backup, BackupState},
    permissions::{MANAGE, VIEW},
    repository::{BackupRepository, BackupStore},
    settings::KEEP_DAYS,
};
use crate::{
    audit::{AuditAction, AuditService},
    jobs::{Enqueue, JOB_TIMEOUT_SECONDS, JobFailure, JobsService},
    settings::SettingsService,
    shared::Actor,
};

/// A download is read in parts of this size, so a large backup never has to
/// fit in memory.
pub const PART_BYTES: u64 = 4 * 1024 * 1024;

pub struct BackupsService {
    repository: Arc<dyn BackupRepository>,
    store: Arc<dyn BackupStore>,
    jobs: Arc<JobsService>,
    settings: Arc<SettingsService>,
    audit: Arc<AuditService>,
    clock: Arc<dyn Clock>,
}

impl BackupsService {
    #[must_use]
    pub fn new(
        repository: Arc<dyn BackupRepository>,
        store: Arc<dyn BackupStore>,
        jobs: Arc<JobsService>,
        settings: Arc<SettingsService>,
        audit: Arc<AuditService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            store,
            jobs,
            settings,
            audit,
            clock,
        }
    }

    /// Newest first.
    pub async fn list(&self, actor: &Actor, page: &PageRequest) -> AppResult<Page<Backup>> {
        actor.require(VIEW)?;
        self.repository.list(page).await
    }

    /// Whether backups share the disk of this server.
    #[must_use]
    pub fn is_local(&self) -> bool {
        self.store.is_local()
    }

    /// Starts a backup as soon as a worker is free.
    pub async fn request(&self, actor: &Actor) -> AppResult<()> {
        actor.require(MANAGE)?;
        let options = Enqueue {
            unique_key: Some(format!("{}:now", BACKUPS_CREATE.kind)),
            ..Enqueue::default()
        };
        let payload = serde_json::Value::Null;
        let queued = self
            .jobs
            .enqueue(BACKUPS_CREATE.kind, payload, options)
            .await?;
        if queued.is_none() {
            return Err(AppError::Conflict(
                "A backup is already waiting or running.".into(),
            ));
        }
        self.audit
            .record(actor, AuditAction::BackupRequested, None)
            .await?;
        Ok(())
    }

    /// Makes a backup, then deletes old ones. Run by the job.
    pub async fn create(&self) -> Result<(), JobFailure> {
        let now = self.clock.now();
        let stopped = now - Duration::seconds(JOB_TIMEOUT_SECONDS);
        self.repository
            .fail_unfinished(stopped, now, "The server stopped during the backup.")
            .await?;
        let backup = Backup::start(now);
        self.repository.insert(&backup).await?;
        match self.store.create(&backup.key).await {
            Ok(size_bytes) => {
                let state = BackupState::Done {
                    finished_at: self.clock.now(),
                    size_bytes,
                };
                self.repository.set_state(backup.id, &state).await?;
            }
            Err(reason) => {
                let state = BackupState::Failed {
                    finished_at: self.clock.now(),
                    reason: reason.clone(),
                };
                self.repository.set_state(backup.id, &state).await?;
                return Err(JobFailure::retry(reason));
            }
        }
        // The backup is safe: trouble with old ones must not make another.
        if let Err(error) = self.delete_old().await {
            tracing::error!(%error, "old backups were not deleted");
        }
        Ok(())
    }

    async fn delete_old(&self) -> AppResult<()> {
        let days = self.settings.snapshot().await?.int(&KEEP_DAYS);
        let before = self.clock.now() - Duration::days(days);
        for backup in self.repository.expired(before).await? {
            // The copy first: a row without one can be deleted again, but a
            // copy without a row would stay forever.
            self.store.delete(&backup.key).await?;
            self.repository.delete(backup.id).await?;
        }
        Ok(())
    }

    /// The backup to download and its size. Only for the Owner; noted in the
    /// audit log. Then read it with [`Self::read_part`].
    pub async fn open(&self, actor: &Actor, id: Uuid) -> AppResult<(Backup, u64)> {
        if !actor.is_owner() {
            return Err(AppError::Forbidden);
        }
        let backup = self.repository.find(id).await?.ok_or(AppError::NotFound)?;
        let BackupState::Done { size_bytes, .. } = backup.state else {
            return Err(AppError::NotFound);
        };
        self.audit
            .record(
                actor,
                AuditAction::BackupDownloaded,
                Some(backup.file_name()),
            )
            .await?;
        Ok((backup, size_bytes))
    }

    /// Up to [`PART_BYTES`] from `start`; empty at the end.
    pub async fn read_part(&self, backup: &Backup, size: u64, start: u64) -> AppResult<Vec<u8>> {
        match size.saturating_sub(start).min(PART_BYTES) {
            0 => Ok(Vec::new()),
            length => self.store.read(&backup.key, start, length).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{access::BuiltinRole, testing::InMemory};

    struct Setup {
        fakes: InMemory,
        service: BackupsService,
        owner: Actor,
        admin: Actor,
        viewer: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let service = fakes.backups_service(Arc::new(fakes.settings_service()));
        let add = |email, role| fakes.add_admin_with_role(email, role);
        Setup {
            owner: add("owner@example.com", BuiltinRole::Owner).await.actor(),
            admin: add("admin@example.com", BuiltinRole::Admin).await.actor(),
            viewer: add("viewer@example.com", BuiltinRole::Viewer).await.actor(),
            fakes,
            service,
        }
    }

    impl Setup {
        async fn backups(&self) -> Vec<Backup> {
            let page = PageRequest::default();
            self.service.list(&self.viewer, &page).await.unwrap().items
        }
    }

    #[tokio::test]
    async fn a_backup_is_stored_and_listed() {
        let setup = setup().await;
        setup.service.create().await.unwrap();
        let backups = setup.backups().await;
        assert_eq!(backups.len(), 1);
        let BackupState::Done { size_bytes, .. } = backups[0].state else {
            panic!("{:?}", backups[0]);
        };
        assert!(size_bytes > 0 && setup.fakes.backups.has(&backups[0].key));
    }

    #[tokio::test]
    async fn a_failure_is_shown_and_tried_again() {
        let setup = setup().await;
        setup.fakes.backups.fail(Some("pg_dump: no space"));
        let failure = setup.service.create().await.unwrap_err();
        assert!(failure.retry && failure.message.contains("no space"));
        let state = &setup.backups().await[0].state;
        assert!(matches!(state, BackupState::Failed { reason, .. } if reason.contains("no space")));
    }

    #[tokio::test]
    async fn old_ones_go_but_never_the_newest_that_worked() {
        let setup = setup().await;
        setup.service.create().await.unwrap();
        setup.fakes.clock.advance(Duration::days(1));
        setup.service.create().await.unwrap();
        let [newest, oldest] = &setup.backups().await[..] else {
            panic!("two backups");
        };

        // Weeks of failures delete nothing.
        setup.fakes.clock.advance(Duration::days(30));
        setup.fakes.backups.fail(Some("down"));
        setup.service.create().await.unwrap_err();
        assert!(setup.fakes.backups.has(&oldest.key));
        setup.service.delete_old().await.unwrap();
        assert!(setup.fakes.backups.has(&newest.key));
        assert!(!setup.fakes.backups.has(&oldest.key));

        setup.fakes.backups.fail(None);
        setup.service.create().await.unwrap();
        assert!(!setup.fakes.backups.has(&newest.key));
        assert_eq!(
            setup.backups().await.len(),
            2,
            "the new one and the failure"
        );
    }

    #[tokio::test]
    async fn one_that_never_finished_is_marked_by_the_next() {
        let setup = setup().await;
        let stuck = Backup::start(setup.fakes.clock.now());
        setup.fakes.backups.insert(&stuck).await.unwrap();
        setup.fakes.clock.advance(Duration::hours(1));
        setup.service.create().await.unwrap();
        let backups = setup.backups().await;
        assert!(matches!(backups[1].state, BackupState::Failed { .. }));
    }

    #[tokio::test]
    async fn only_the_owner_downloads_and_it_is_noted() {
        let setup = setup().await;
        setup.service.create().await.unwrap();
        let id = setup.backups().await[0].id;
        for actor in [&setup.admin, &setup.viewer] {
            let refused = setup.service.open(actor, id).await;
            assert!(matches!(refused, Err(AppError::Forbidden)));
        }
        let (backup, size) = setup.service.open(&setup.owner, id).await.unwrap();
        let part = setup.service.read_part(&backup, size, 1).await.unwrap();
        assert_eq!(part.len() as u64, size - 1);
        let end = setup.service.read_part(&backup, size, size).await.unwrap();
        assert_eq!(end, [] as [u8; 0]);
        let entries = setup.fakes.audit.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].action, AuditAction::BackupDownloaded);
    }

    #[tokio::test]
    async fn back_up_now_queues_one_job() {
        let setup = setup().await;
        let refused = setup.service.request(&setup.viewer).await;
        assert!(matches!(refused, Err(AppError::Forbidden)));
        setup.service.request(&setup.admin).await.unwrap();
        let again = setup.service.request(&setup.admin).await;
        assert!(matches!(again, Err(AppError::Conflict(_))));
        assert_eq!(setup.fakes.jobs.all().len(), 1);
    }
}
