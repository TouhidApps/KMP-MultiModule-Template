use std::sync::Arc;

use app_core::{
    clock::Clock,
    error::AppResult,
    pagination::{Page, PageRequest},
};
use chrono::Duration;

use super::{
    model::{CallFilter, CallStats, OutgoingCall},
    permissions::VIEW,
    recorder::CallRecorder,
    repository::OutgoingCallRepository,
    settings::KEEP_DAYS,
};
use crate::{
    settings::SettingsService,
    shared::{Actor, hour_of},
};

pub struct OutgoingCallsService {
    recorder: Arc<CallRecorder>,
    repository: Arc<dyn OutgoingCallRepository>,
    settings: Arc<SettingsService>,
    clock: Arc<dyn Clock>,
}

impl OutgoingCallsService {
    #[must_use]
    pub fn new(
        recorder: Arc<CallRecorder>,
        repository: Arc<dyn OutgoingCallRepository>,
        settings: Arc<SettingsService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            recorder,
            repository,
            settings,
            clock,
        }
    }

    /// Saves the calls recorded since the last time. When that fails they
    /// wait for the next try.
    pub async fn save_recorded(&self) -> AppResult<()> {
        let batch = self.recorder.take();
        if batch.is_empty() {
            return Ok(());
        }
        let saved = self.repository.save(&batch).await;
        if saved.is_err() {
            self.recorder.put_back(batch);
        }
        saved
    }

    pub async fn list(
        &self,
        actor: &Actor,
        filter: &CallFilter,
        page: &PageRequest,
    ) -> AppResult<Page<OutgoingCall>> {
        actor.require(VIEW)?;
        self.repository.list(filter, page).await
    }

    /// The last 24 hours (full hours, so up to 25).
    pub async fn stats(&self, actor: &Actor) -> AppResult<Vec<CallStats>> {
        actor.require(VIEW)?;
        let since = hour_of(self.clock.now() - Duration::hours(24));
        self.repository.stats(since).await
    }

    /// Deletes what is older than the "Keep calls for" setting.
    pub async fn delete_old(&self) -> AppResult<u64> {
        let days = self.settings.snapshot().await?.int(&KEEP_DAYS);
        let cutoff = hour_of(self.clock.now() - Duration::days(days));
        self.repository.delete_before(cutoff).await
    }
}

#[cfg(test)]
mod tests {
    use app_core::error::AppError;
    use uuid::Uuid;

    use super::*;
    use crate::{
        access::BuiltinRole,
        outgoing_calls::{CallTally, FinishedCall, Operation, Provider},
        shared::PermissionSet,
        testing::InMemory,
    };

    struct Setup {
        fakes: InMemory,
        service: OutgoingCallsService,
        viewer: Actor,
    }

    async fn setup() -> Setup {
        let fakes = InMemory::new();
        let service = fakes.outgoing_calls_service(Arc::new(fakes.settings_service()));
        let viewer = fakes
            .add_admin_with_role("viewer@example.com", BuiltinRole::Viewer)
            .await
            .actor();
        Setup {
            fakes,
            service,
            viewer,
        }
    }

    impl Setup {
        fn call(&self, operation: Operation, duration_ms: u64, error: Option<&str>) {
            self.fakes.calls.record(FinishedCall {
                operation,
                started_at: self.fakes.clock.now(),
                duration_ms,
                status: Some(if error.is_some() { 503 } else { 200 }),
                error: error.map(str::to_owned),
                place: Some("push.send".into()),
                request_id: Some(Uuid::from_u128(u128::from(duration_ms))),
            });
        }

        async fn find(&self, filter: CallFilter) -> Vec<OutgoingCall> {
            let page = PageRequest::default();
            let found = self.service.list(&self.viewer, &filter, &page).await;
            found.unwrap().items
        }
    }

    #[tokio::test]
    async fn every_call_is_counted_and_frequent_ones_listed_only_when_they_fail() {
        let setup = setup().await;
        setup.call(Operation::PushSend, 100, None);
        setup.call(Operation::PushSend, 200, None);
        setup.call(Operation::PushSend, 900, Some("refused ada@example.com"));
        setup.call(Operation::EmailSend, 50, None);
        setup.service.save_recorded().await.unwrap();

        let stats = setup.service.stats(&setup.viewer).await.unwrap();
        let push = stats[0];
        assert_eq!(push.operation, Operation::PushSend);
        let expected = CallTally {
            calls: 3,
            failures: 1,
            total_ms: 1_200,
            slowest_ms: 900,
        };
        assert_eq!((push.tally, push.tally.average_ms()), (expected, 400));
        assert_eq!(setup.find(CallFilter::default()).await.len(), 2);
        let failed = setup.find(CallFilter {
            failed_only: true,
            ..CallFilter::default()
        });
        let failed = failed.await;
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].error.as_deref(), Some("refused ***@***"));
    }

    #[tokio::test]
    async fn calls_are_found_by_service_text_and_request() {
        let setup = setup().await;
        setup.call(Operation::EmailSend, 7, Some("mailbox full"));
        setup.call(Operation::PushSignIn, 8, None);
        setup.service.save_recorded().await.unwrap();

        let email = CallFilter {
            provider: Some(Provider::Email),
            ..CallFilter::default()
        };
        let by_id = Uuid::from_u128(8).to_string();
        for (filter, operation) in [
            (email, Operation::EmailSend),
            (
                CallFilter::default().searching("MAILBOX"),
                Operation::EmailSend,
            ),
            (
                CallFilter::default().searching(&by_id),
                Operation::PushSignIn,
            ),
        ] {
            let found = setup.find(filter).await;
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].operation, operation);
        }
    }

    #[tokio::test]
    async fn nothing_is_lost_or_counted_twice_while_the_database_is_away() {
        let setup = setup().await;
        setup.fakes.outgoing_calls.go_away(true);
        setup.call(Operation::EmailSend, 10, None);
        assert!(setup.service.save_recorded().await.is_err());
        setup.call(Operation::EmailSend, 20, None);
        assert!(setup.service.save_recorded().await.is_err());
        setup.fakes.outgoing_calls.go_away(false);
        setup.service.save_recorded().await.unwrap();
        setup.service.save_recorded().await.unwrap();

        let stats = setup.service.stats(&setup.viewer).await.unwrap();
        assert_eq!((stats[0].tally.calls, stats[0].tally.total_ms), (2, 30));
        assert_eq!(setup.find(CallFilter::default()).await.len(), 2);
    }

    #[tokio::test]
    async fn a_flood_is_counted_but_not_kept() {
        let setup = setup().await;
        for number in 0..1_500 {
            setup.call(Operation::PushSend, number, Some("down"));
        }
        let batch = setup.fakes.calls.take();

        assert_eq!(batch.calls.len(), 1_000);
        assert_eq!(batch.calls[0].duration_ms, 500, "the newest stay");
        let calls: u64 = batch.tallies.values().map(|tally| tally.calls).sum();
        assert_eq!(calls, 1_500);
    }

    #[tokio::test]
    async fn old_calls_are_deleted() {
        let setup = setup().await;
        setup.call(Operation::EmailSend, 1, None);
        setup.fakes.clock.advance(Duration::days(15));
        setup.call(Operation::EmailSend, 2, None);
        setup.service.save_recorded().await.unwrap();

        assert_eq!(setup.service.delete_old().await.unwrap(), 1);
        assert_eq!(setup.find(CallFilter::default()).await[0].duration_ms, 2);
    }

    #[tokio::test]
    async fn the_permission_is_needed() {
        let setup = setup().await;
        let nobody = Actor {
            permissions: PermissionSet::from_keys(["users.view"]),
            ..setup.viewer.clone()
        };
        let page = PageRequest::default();
        let filter = CallFilter::default();
        let list = setup.service.list(&nobody, &filter, &page).await;

        assert!(matches!(list, Err(AppError::Forbidden)));
        let stats = setup.service.stats(&nobody).await;
        assert!(matches!(stats, Err(AppError::Forbidden)));
    }
}
