//! Notes calls to other services for the outgoing call log
//! ([`app_domain::outgoing_calls`]).
//!
//! An adapter wraps each call: [`Call::start`] before it, [`Call::finish`]
//! after it. A call that is dropped in between, because the request went away
//! or the job ran out of time, is noted as failed.

use std::{
    error::Error,
    fmt::Write as _,
    sync::Arc,
    time::{Duration, Instant},
};

use app_domain::outgoing_calls::{CallRecorder, FinishedCall, Operation, OutgoingCallsService};
use chrono::{DateTime, Utc};

use crate::telemetry::{Caller, caller};

const SAVE_EVERY: Duration = Duration::from_secs(5);
/// While the database is away.
const SAVE_PAUSE: Duration = Duration::from_secs(30);

pub struct Call {
    recorder: Arc<CallRecorder>,
    operation: Operation,
    started_at: DateTime<Utc>,
    started: Instant,
    caller: Caller,
    finished: bool,
}

impl Call {
    /// Remembers the request or job that makes the call.
    #[must_use]
    pub fn start(recorder: &Arc<CallRecorder>, operation: Operation) -> Self {
        Self {
            recorder: recorder.clone(),
            operation,
            started_at: Utc::now(),
            started: Instant::now(),
            caller: caller(),
            finished: false,
        }
    }

    /// `status` is the HTTP status or SMTP code of the answer, `error` why it
    /// did not work. Never pass a token, an address or contents.
    pub fn finish(mut self, status: Option<u16>, error: Option<String>) {
        self.finished = true;
        self.note(status, error);
    }

    fn note(&mut self, status: Option<u16>, error: Option<String>) {
        let caller = std::mem::take(&mut self.caller);
        self.recorder.record(FinishedCall {
            operation: self.operation,
            started_at: self.started_at,
            duration_ms: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            status,
            error,
            place: caller.place,
            request_id: caller.request_id,
        });
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        if !self.finished {
            self.note(None, Some("stopped before there was an answer".into()));
        }
    }
}

/// The error with what caused it. Libraries often say only "error sending
/// request"; the cause says "connection refused".
#[must_use]
pub fn with_causes(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let cause_text = cause.to_string();
        if !text.contains(&cause_text) {
            let _ = write!(text, ": {cause_text}");
        }
        source = cause.source();
    }
    text
}

/// Saves the recorded calls every few seconds, for as long as the server runs.
pub async fn save_to(service: Arc<OutgoingCallsService>) {
    loop {
        tokio::time::sleep(SAVE_EVERY).await;
        if let Err(error) = service.save_recorded().await {
            tracing::warn!(%error, "could not store outgoing calls; trying again");
            tokio::time::sleep(SAVE_PAUSE).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_call_is_a_failure() {
        let recorder = Arc::new(CallRecorder::default());
        Call::start(&recorder, Operation::EmailSend).finish(Some(250), None);
        drop(Call::start(&recorder, Operation::EmailSend));

        let calls = recorder.take().calls;
        assert_eq!((calls[0].status, &calls[0].error), (Some(250), &None));
        assert!(calls[1].error.as_deref().unwrap().contains("stopped"));
    }

    #[test]
    fn causes_are_added_once() {
        #[derive(Debug)]
        struct Outer(std::io::Error);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("sending failed")
            }
        }
        impl Error for Outer {
            fn source(&self) -> Option<&(dyn Error + 'static)> {
                Some(&self.0)
            }
        }

        let refused = || std::io::Error::other("connection refused");
        assert_eq!(
            with_causes(&Outer(refused())),
            "sending failed: connection refused"
        );
        assert_eq!(with_causes(&refused()), "connection refused");
    }
}
