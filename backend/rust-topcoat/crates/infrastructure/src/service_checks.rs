//! Tries the services this server needs, for the system health page.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::clock::Clock;
use app_domain::{
    shared::{ServiceCheck, ServiceState},
    system_health::{CheckedService, CheckedServices, ServiceChecks},
};
use async_trait::async_trait;
use tokio::{sync::Mutex, task::JoinSet};

/// Results are shown again for this long.
const KEEP_SECONDS: i64 = 60;
const TIMEOUT: Duration = Duration::from_secs(10);

/// The name on the page, and how to try it.
pub type NamedCheck = (&'static str, Arc<dyn ServiceCheck>);

pub struct LiveServiceChecks {
    services: Vec<NamedCheck>,
    clock: Arc<dyn Clock>,
    timeout: Duration,
    /// Locked while the services are tried, so a second request waits for the
    /// same results.
    last: Mutex<Option<CheckedServices>>,
}

impl LiveServiceChecks {
    #[must_use]
    pub fn new(services: Vec<NamedCheck>, clock: Arc<dyn Clock>) -> Self {
        Self {
            services,
            clock,
            timeout: TIMEOUT,
            last: Mutex::new(None),
        }
    }

    /// All at once, so the slowest decides how long it takes.
    async fn try_all(&self) -> Vec<CheckedService> {
        let mut running = JoinSet::new();
        for (index, (name, service)) in self.services.iter().enumerate() {
            let (name, service, timeout) = (*name, service.clone(), self.timeout);
            running.spawn(async move {
                let started = Instant::now();
                let state = tokio::time::timeout(timeout, service.check())
                    .await
                    .unwrap_or_else(|_| {
                        let seconds = timeout.as_secs();
                        ServiceState::Failed(format!("No answer within {seconds} seconds."))
                    });
                let took_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                let checked = CheckedService {
                    name,
                    state,
                    took_ms,
                };
                (index, checked)
            });
        }
        let mut done = running.join_all().await;
        done.sort_by_key(|(index, _)| *index);
        done.into_iter().map(|(_, checked)| checked).collect()
    }
}

#[async_trait]
impl ServiceChecks for LiveServiceChecks {
    async fn results(&self) -> CheckedServices {
        let mut last = self.last.lock().await;
        let now = self.clock.now();
        if let Some(results) = last.as_ref()
            && (now - results.checked_at).num_seconds() < KEEP_SECONDS
        {
            return results.clone();
        }
        let results = CheckedServices {
            checked_at: now,
            services: self.try_all().await,
        };
        *last = Some(results.clone());
        results
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use app_core::clock::FixedClock;

    use super::*;

    /// Counts how often it is asked.
    struct Counting(AtomicU32);

    #[async_trait]
    impl ServiceCheck for Counting {
        async fn check(&self) -> ServiceState {
            self.0.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            ServiceState::Working("fine".into())
        }
    }

    struct Hanging;

    #[async_trait]
    impl ServiceCheck for Hanging {
        async fn check(&self) -> ServiceState {
            std::future::pending().await
        }
    }

    fn clock() -> Arc<FixedClock> {
        Arc::new(FixedClock::at(chrono::Utc::now()))
    }

    #[tokio::test]
    async fn services_are_asked_once_a_minute_however_many_ask() {
        let (service, clock) = (Arc::new(Counting(AtomicU32::new(0))), clock());
        let checks = LiveServiceChecks::new(vec![("Email", service.clone())], clock.clone());
        let (first, second) = tokio::join!(checks.results(), checks.results());
        assert_eq!(first, second);
        assert_eq!(service.0.load(Ordering::SeqCst), 1);

        clock.advance(chrono::Duration::seconds(61));
        let later = checks.results().await;
        assert!(later.checked_at > first.checked_at);
        assert_eq!(service.0.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_service_that_hangs_does_not_hold_up_the_others() {
        let working = Arc::new(Counting(AtomicU32::new(0)));
        let services: Vec<NamedCheck> = vec![("Email", Arc::new(Hanging)), ("Files", working)];
        let checks = LiveServiceChecks {
            timeout: Duration::from_millis(20),
            ..LiveServiceChecks::new(services, clock())
        };
        let checked = checks.results().await.services;
        assert!(
            matches!(&checked[0].state, ServiceState::Failed(why) if why.contains("No answer"))
        );
        assert!(matches!(checked[1].state, ServiceState::Working(_)));
        assert_eq!((checked[0].name, checked[1].name), ("Email", "Files"));
    }
}
