use std::sync::{Mutex, MutexGuard, PoisonError};

use super::model::{CallBatch, FinishedCall};

/// Listed calls kept in memory. More than this between two saves, or while
/// the database is away, are only counted.
const MAX_WAITING: usize = 1_000;

/// Where adapters note their calls. One per process, shared by all of them.
#[derive(Debug, Default)]
pub struct CallRecorder(Mutex<CallBatch>);

impl CallRecorder {
    /// Never waits and never fails.
    pub fn record(&self, call: FinishedCall) {
        let mut waiting = self.lock();
        waiting.add(call);
        keep_newest(&mut waiting);
    }

    /// Everything since the last time.
    #[must_use]
    pub fn take(&self) -> CallBatch {
        std::mem::take(&mut *self.lock())
    }

    /// For a batch that could not be saved.
    pub(super) fn put_back(&self, mut batch: CallBatch) {
        let mut waiting = self.lock();
        for (key, tally) in std::mem::take(&mut waiting.tallies) {
            batch.tallies.entry(key).or_default().add(tally);
        }
        batch.calls.append(&mut waiting.calls);
        keep_newest(&mut batch);
        *waiting = batch;
    }

    fn lock(&self) -> MutexGuard<'_, CallBatch> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn keep_newest(batch: &mut CallBatch) {
    let extra = batch.calls.len().saturating_sub(MAX_WAITING);
    batch.calls.drain(..extra);
}
