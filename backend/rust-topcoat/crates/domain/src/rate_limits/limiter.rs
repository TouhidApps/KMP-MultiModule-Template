use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use chrono::{DateTime, Utc};

use super::model::{BlockedTimes, CallCounts, CallTally, Caller, CallerKind};
use crate::shared::hour_of;

/// Callers with fewer calls in an hour are not saved, unless one was refused.
pub const BUSY_CALLS_PER_HOUR: u64 = 60;

/// Callers of one kind that are remembered at once. Each kind has its own
/// room, so made-up install IDs can't push addresses out.
const MAX_CALLERS: usize = 50_000;

/// Calls in this minute and the one before.
#[derive(Debug, Clone, Copy, Default)]
struct Window {
    minute: i64,
    previous: u32,
    current: u32,
}

impl Window {
    fn at(mut self, minute: i64) -> Self {
        if minute != self.minute {
            self.previous = if minute == self.minute + 1 {
                self.current
            } else {
                0
            };
            self.current = 0;
            self.minute = minute;
        }
        self
    }

    /// The calls of the last 60 seconds: those of this minute, and the part
    /// of the last one that is still inside.
    fn used(self, second: i64) -> u64 {
        let left = u64::try_from(60 - second).unwrap_or(0);
        u64::from(self.previous) * left / 60 + u64::from(self.current)
    }

    /// Seconds until a call fits again.
    fn wait(self, now: i64, limit: u32) -> u64 {
        (1..120)
            .find(|wait| {
                let then = now + wait;
                let used = self.at(then.div_euclid(60)).used(then.rem_euclid(60));
                used < u64::from(limit)
            })
            .unwrap_or(120)
            .unsigned_abs()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Hour {
    counted: CallTally,
    saved: CallTally,
}

impl Hour {
    fn is_busy(self) -> bool {
        self.counted.calls >= BUSY_CALLS_PER_HOUR || self.counted.blocked > 0
    }
}

#[derive(Default)]
struct State {
    windows: [HashMap<Caller, Window>; 3],
    cleaned_minute: i64,
    /// Every caller in `hour`.
    callers: [HashMap<Caller, Hour>; 3],
    hour: DateTime<Utc>,
    /// Not saved yet.
    waiting: CallCounts,
}

fn slot(kind: CallerKind) -> usize {
    match kind {
        CallerKind::Address => 0,
        CallerKind::Install => 1,
        CallerKind::User => 2,
    }
}

impl State {
    /// Forgets minutes and hours that are over.
    fn move_to(&mut self, now: DateTime<Utc>) {
        let minute = now.timestamp().div_euclid(60);
        if minute != self.cleaned_minute {
            self.cleaned_minute = minute;
            for windows in &mut self.windows {
                windows.retain(|_, window| window.minute >= minute - 1);
            }
        }
        let hour = hour_of(now);
        if hour != self.hour {
            self.collect();
            self.callers = Default::default();
            self.hour = hour;
        }
    }

    /// Adds what busy callers did since the last time to `waiting`.
    fn collect(&mut self) {
        for (caller, hour) in self.callers.iter_mut().flatten() {
            if !hour.is_busy() || hour.counted == hour.saved {
                continue;
            }
            let more = CallTally {
                calls: hour.counted.calls - hour.saved.calls,
                blocked: hour.counted.blocked - hour.saved.blocked,
            };
            self.waiting.add_caller(self.hour, caller, more);
            hour.saved = hour.counted;
        }
    }

    /// Whether a call fits, and counts it when it does. `Err`: the seconds to
    /// wait. Refused calls don't count, or a client that keeps trying would
    /// never get through again.
    fn take(&mut self, caller: &Caller, limit: u32, now: i64) -> Result<(), u64> {
        let windows = &mut self.windows[slot(caller.kind)];
        let minute = now.div_euclid(60);
        if !windows.contains_key(caller) {
            if windows.len() >= MAX_CALLERS {
                return Ok(());
            }
            windows.insert(caller.clone(), Window::default());
        }
        let Some(stored) = windows.get_mut(caller) else {
            return Ok(());
        };
        let window = stored.at(minute);
        if window.used(now.rem_euclid(60)) >= u64::from(limit) {
            *stored = window;
            return Err(window.wait(now, limit));
        }
        *stored = Window {
            current: window.current.saturating_add(1),
            ..window
        };
        Ok(())
    }

    fn count(&mut self, caller: &Caller, tally: CallTally) {
        let callers = &mut self.callers[slot(caller.kind)];
        if let Some(hour) = callers.get_mut(caller) {
            hour.counted.add(tally);
        } else if callers.len() < MAX_CALLERS {
            let hour = Hour {
                counted: tally,
                ..Hour::default()
            };
            callers.insert(caller.clone(), hour);
        }
    }
}

/// Counts the calls of the last minute per caller, in memory. Shared by every
/// request of this server.
#[derive(Default)]
pub struct RateLimiter(Mutex<State>);

impl RateLimiter {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts a request; once each, before [`Self::check`].
    pub fn count_call(&self, now: DateTime<Utc>) {
        let mut state = self.state();
        state.move_to(now);
        let hour = state.hour;
        state.waiting.traffic.entry(hour).or_default().calls += 1;
    }

    /// Counts the request for `caller` and refuses it when the caller had
    /// `limit` in the last minute. `None`: no limit. `Err`: the seconds to
    /// wait.
    pub fn check(
        &self,
        caller: &Caller,
        limit: Option<u32>,
        route: &str,
        now: DateTime<Utc>,
    ) -> Result<(), u64> {
        let mut state = self.state();
        state.move_to(now);
        let result = limit.map_or(Ok(()), |limit| state.take(caller, limit, now.timestamp()));
        let blocked = u64::from(result.is_err());
        state.count(caller, CallTally { calls: 1, blocked });
        if result.is_err() {
            let hour = state.hour;
            state.waiting.traffic.entry(hour).or_default().blocked += 1;
            let times = BlockedTimes {
                times: 1,
                last_at: now,
            };
            state.waiting.add_blocked(hour, caller, route, times);
        }
        result
    }

    /// What there is to save.
    pub fn take_counts(&self, now: DateTime<Utc>) -> CallCounts {
        let mut state = self.state();
        state.move_to(now);
        state.collect();
        std::mem::take(&mut state.waiting)
    }

    /// After a failed save: they wait for the next one.
    pub fn put_back(&self, counts: CallCounts) {
        self.state().waiting.merge(counts);
    }

    /// Drops what is not saved yet. The limit stays.
    pub fn forget(&self, caller: &Caller) {
        let mut state = self.state();
        state.callers[slot(caller.kind)].remove(caller);
        state
            .waiting
            .callers
            .retain(|(_, other), _| other != caller);
        state
            .waiting
            .blocked
            .retain(|(_, other, _), _| other != caller);
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone};
    use uuid::Uuid;

    use super::*;

    const ROUTE: &str = "GET /api/v1/faqs";

    fn start() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).unwrap()
    }

    fn caller(number: u128) -> Caller {
        Caller::install(Uuid::from_u128(number))
    }

    /// How many of `calls` are let through at `second`.
    fn passed(limiter: &RateLimiter, who: u128, calls: u32, second: i64) -> u32 {
        let now = start() + Duration::seconds(second);
        (0..calls)
            .map(|_| limiter.check(&caller(who), Some(10), ROUTE, now))
            .map(|answer| u32::from(answer.is_ok()))
            .sum()
    }

    #[test]
    fn the_limit_is_per_caller_and_slides() {
        let limiter = RateLimiter::default();
        assert_eq!(passed(&limiter, 1, 15, 50), 10);
        assert_eq!(passed(&limiter, 2, 15, 50), 10, "another caller");
        // No fresh start at the full minute: 5 of the 10 still count.
        assert_eq!(passed(&limiter, 1, 15, 60), 0);
        assert_eq!(passed(&limiter, 1, 15, 90), 5);
        assert_eq!(passed(&limiter, 1, 15, 300), 10);
    }

    #[test]
    fn the_wait_is_long_enough_and_trying_does_not_extend_it() {
        let limiter = RateLimiter::default();
        passed(&limiter, 1, 10, 20);
        let at = |second| start() + Duration::seconds(second);
        let wait = limiter
            .check(&caller(1), Some(10), ROUTE, at(20))
            .unwrap_err();
        let end = 20 + i64::try_from(wait).unwrap();
        assert!((41..=60).contains(&wait), "{wait}");

        passed(&limiter, 1, 500, end - 1);
        assert_eq!(passed(&limiter, 1, 1, end), 1);
    }

    #[test]
    fn only_busy_and_refused_callers_are_saved_and_only_what_is_new() {
        let limiter = RateLimiter::default();
        let many = |who, calls| {
            for _ in 0..calls {
                limiter.count_call(start());
                limiter.check(&caller(who), None, ROUTE, start()).unwrap();
            }
        };
        many(1, 59);
        many(2, 60);
        passed(&limiter, 3, 12, 0);

        let first = limiter.take_counts(start());
        let hour = start();
        assert_eq!(
            first.traffic[&hour],
            CallTally {
                calls: 119,
                blocked: 2
            }
        );
        let keys: Vec<_> = first.callers.keys().map(|(_, who)| who.clone()).collect();
        assert_eq!(keys, [caller(2), caller(3)]);
        let blocked = first.blocked[&(hour, caller(3), ROUTE.to_owned())];
        assert_eq!(blocked.times, 2);

        many(1, 1);
        many(2, 1);
        let second = limiter.take_counts(start());
        assert_eq!(second.callers[&(hour, caller(1))].calls, 60);
        assert_eq!(second.callers[&(hour, caller(2))].calls, 1);
        assert!(limiter.take_counts(start()).is_empty());
    }

    #[test]
    fn an_hour_is_finished_under_its_own_name() {
        let limiter = RateLimiter::default();
        passed(&limiter, 1, 70, 0);
        passed(&limiter, 1, 1, 3_600);
        let counts = limiter.take_counts(start() + Duration::hours(1));
        let callers: Vec<_> = counts.callers.into_iter().collect();
        assert_eq!(callers.len(), 1);
        assert_eq!(callers[0].0, (start(), caller(1)));
        assert_eq!(callers[0].1.calls, 70);
    }

    #[test]
    fn a_flood_of_made_up_callers_does_not_fill_the_memory() {
        let limiter = RateLimiter::default();
        for number in 0..60_000 {
            let _ = limiter.check(&caller(number), Some(10), ROUTE, start());
        }
        let state = limiter.state();
        assert_eq!(state.windows[1].len(), MAX_CALLERS);
        assert_eq!(state.callers[1].len(), MAX_CALLERS);
        drop(state);
        let address = Caller::address("203.0.113.7".parse().unwrap());
        for _ in 0..10 {
            limiter.check(&address, Some(10), ROUTE, start()).unwrap();
        }
        assert!(limiter.check(&address, Some(10), ROUTE, start()).is_err());
    }
}
