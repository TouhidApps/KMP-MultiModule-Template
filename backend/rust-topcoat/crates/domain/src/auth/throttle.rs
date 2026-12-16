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
    failures: Mutex<Failures>,
}

#[derive(Debug)]
struct Failures {
    by_key: HashMap<String, Vec<DateTime<Utc>>>,
    /// Old keys are dropped when there are this many.
    clean_at: usize,
}

/// Fewer keys than this are never worth a clean-up.
const MIN_KEYS: usize = 1_024;

impl LoginThrottle {
    #[must_use]
    pub fn new(max_failures: usize, window: Duration) -> Self {
        Self {
            max_failures,
            window,
            failures: Mutex::new(Failures {
                by_key: HashMap::new(),
                clean_at: MIN_KEYS,
            }),
        }
    }

    pub fn is_locked(&self, key: &str, now: DateTime<Utc>) -> bool {
        let mut failures = self.failures.lock().expect("throttle lock poisoned");
        let Some(attempts) = failures.by_key.get_mut(key) else {
            return false;
        };
        attempts.retain(|at| now - *at < self.window);
        attempts.len() >= self.max_failures
    }

    pub fn record_failure(&self, key: &str, now: DateTime<Utc>) {
        let mut failures = self.failures.lock().expect("throttle lock poisoned");
        // Without this, every key ever seen would stay in memory. Doubling the
        // limit keeps the cost per call small.
        if failures.by_key.len() >= failures.clean_at {
            failures
                .by_key
                .retain(|_, attempts| attempts.last().is_some_and(|at| now - *at < self.window));
            failures.clean_at = MIN_KEYS.max(failures.by_key.len() * 2);
        }
        failures.by_key.entry(key.to_owned()).or_default().push(now);
    }

    pub fn reset(&self, key: &str) {
        self.failures
            .lock()
            .expect("throttle lock poisoned")
            .by_key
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
    fn keys_of_past_windows_do_not_stay_in_memory() {
        let throttle = LoginThrottle::new(1, Duration::minutes(15));
        for number in 0..MIN_KEYS {
            throttle.record_failure(&number.to_string(), start());
        }
        let later = start() + Duration::minutes(16);
        throttle.record_failure("ada", later);

        assert_eq!(throttle.failures.lock().unwrap().by_key.len(), 1);
        assert!(throttle.is_locked("ada", later));
    }

    #[test]
    fn reset_clears_failures() {
        let throttle = LoginThrottle::new(1, Duration::minutes(15));
        throttle.record_failure("ada", start());
        throttle.reset("ada");
        assert!(!throttle.is_locked("ada", start()));
    }
}
