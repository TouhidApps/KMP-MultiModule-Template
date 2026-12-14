use std::{collections::HashMap, sync::Mutex};

use chrono::{DateTime, Duration, Utc};

/// Locks an account key (e.g. an email) after too many failed sign-ins.
///
/// In-memory, so it protects a single server process. Behind a load balancer,
/// move the counters to Redis or PostgreSQL behind the same methods.
#[derive(Debug)]
pub struct LoginThrottle {
    max_failures: usize,
    window: Duration,
    failures: Mutex<HashMap<String, Vec<DateTime<Utc>>>>,
}

impl LoginThrottle {
    #[must_use]
    pub fn new(max_failures: usize, window: Duration) -> Self {
        Self {
            max_failures,
            window,
            failures: Mutex::new(HashMap::new()),
        }
    }

    pub fn is_locked(&self, key: &str, now: DateTime<Utc>) -> bool {
        let mut failures = self.failures.lock().expect("throttle lock poisoned");
        let Some(attempts) = failures.get_mut(key) else {
            return false;
        };
        attempts.retain(|at| now - *at < self.window);
        attempts.len() >= self.max_failures
    }

    pub fn record_failure(&self, key: &str, now: DateTime<Utc>) {
        let mut failures = self.failures.lock().expect("throttle lock poisoned");
        failures.entry(key.to_owned()).or_default().push(now);
    }

    pub fn reset(&self, key: &str) {
        self.failures
            .lock()
            .expect("throttle lock poisoned")
            .remove(key);
    }
}

impl Default for LoginThrottle {
    /// Five failures within fifteen minutes.
    fn default() -> Self {
        Self::new(5, Duration::minutes(15))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> DateTime<Utc> {
        DateTime::from_timestamp(1_700_000_000, 0).unwrap()
    }

    #[test]
    fn locks_after_max_failures_and_unlocks_after_the_window() {
        let throttle = LoginThrottle::new(2, Duration::minutes(15));
        let now = start();

        throttle.record_failure("ada", now);
        assert!(!throttle.is_locked("ada", now));
        throttle.record_failure("ada", now);
        assert!(throttle.is_locked("ada", now));
        assert!(!throttle.is_locked("grace", now));

        assert!(!throttle.is_locked("ada", now + Duration::minutes(16)));
    }

    #[test]
    fn reset_clears_failures() {
        let throttle = LoginThrottle::new(1, Duration::minutes(15));
        throttle.record_failure("ada", start());
        throttle.reset("ada");
        assert!(!throttle.is_locked("ada", start()));
    }
}
