//! Logging, and the capture of errors for the server error log.
//!
//! Code logs with `tracing` and nothing else. What it logs at `error` level,
//! and every panic, also goes to the [`ErrorInbox`], with the request or job
//! it happened in ([`request_span`], [`job_span`]). [`ErrorInbox::save_to`]
//! writes it to the database in the background, so a failing request never
//! waits for its own error report.

use std::{
    fmt::{Debug, Write as _},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use app_core::config::AppEnv;
use app_domain::server_errors::{CapturedError, ServerErrorSource, ServerErrorsService};
use chrono::Utc;
use tokio::sync::mpsc;
use tracing::{
    Event, Level, Span, Subscriber,
    field::{Field, Visit},
    span,
};
use tracing_subscriber::{
    EnvFilter, Layer, Registry, fmt,
    layer::{Context, Layered, SubscriberExt},
    registry::LookupSpan,
    util::SubscriberInitExt,
};
use uuid::Uuid;

/// Target of the spans that say what the server is doing.
const ORIGIN: &str = "origin";
const PANIC: &str = "panic";
/// Errors waiting to be saved. When more arrive at once, the rest is only in
/// the log output.
const CAPACITY: usize = 500;
const BATCH: usize = 100;
/// While the database is away: tries, and the pause between them.
const SAVE_ATTEMPTS: u32 = 30;
const SAVE_PAUSE: Duration = Duration::from_secs(10);

/// Logs to stdout: readable text in UAT, JSON lines in PROD for log shippers.
/// The level comes from `RUST_LOG` (default `info`). What it hides is not
/// captured either, so never set it to `off`. Panics are logged too, with a backtrace when
/// `RUST_BACKTRACE=1`.
#[must_use]
pub fn init(env: AppEnv) -> ErrorInbox {
    let (capture, inbox) = capture();
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let output = fmt::layer().with_target(false);
    if env.is_prod() {
        subscriber(filter, capture, output.json()).init();
    } else {
        subscriber(filter, capture, output).init();
    }
    // The default hook stays: it prints to stderr even when the panic came
    // from the logging itself, where `log_panic` can't log.
    let to_stderr = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        to_stderr(info);
        log_panic(info);
    }));
    inbox
}

/// One filter for everything, not one per layer: with those, `SQLx` asking
/// "is debug on?" after a query makes the next error disappear from every
/// layer (`an_error_right_after_a_query_is_not_lost`).
fn subscriber<L>(
    filter: EnvFilter,
    capture: Capture,
    output: L,
) -> impl Subscriber + Send + Sync + 'static
where
    L: Layer<Layered<Capture, Layered<EnvFilter, Registry>>> + Send + Sync + 'static,
{
    tracing_subscriber::registry()
        .with(filter)
        .with(capture)
        .with(output)
}

/// Runs where it panicked, so the request or job span is still entered.
fn log_panic(info: &std::panic::PanicHookInfo<'_>) {
    let message = info.payload_as_str().unwrap_or("no message");
    let backtrace = std::backtrace::Backtrace::capture();
    let backtrace = (backtrace.status() == std::backtrace::BacktraceStatus::Captured)
        .then(|| backtrace.to_string());
    tracing::error!(
        target: PANIC,
        error = message,
        file = info.location().map(std::panic::Location::file),
        line = info.location().map(std::panic::Location::line),
        backtrace = backtrace.as_deref(),
        "panicked"
    );
}

/// Everything logged inside belongs to this request. `route` is the pattern
/// (`/admin/users/{user_id}`), never the real address.
#[must_use]
pub fn request_span(id: Uuid, method: &str, route: &str) -> Span {
    tracing::error_span!(target: ORIGIN, "request", %id, method, route)
}

/// Everything logged inside belongs to this run of a background job.
#[must_use]
pub fn job_span(id: Uuid, kind: &str) -> Span {
    tracing::error_span!(target: ORIGIN, "job", %id, kind)
}

fn capture() -> (Capture, ErrorInbox) {
    let (sender, receiver) = mpsc::channel(CAPACITY);
    let dropped = Arc::new(AtomicU64::new(0));
    (
        Capture {
            sender,
            dropped: dropped.clone(),
        },
        ErrorInbox { receiver, dropped },
    )
}

/// The captured errors, waiting to be saved.
pub struct ErrorInbox {
    receiver: mpsc::Receiver<CapturedError>,
    dropped: Arc<AtomicU64>,
}

impl ErrorInbox {
    /// Saves errors as they come, for as long as the server runs.
    pub async fn save_to(mut self, service: Arc<ServerErrorsService>) {
        let mut batch = Vec::with_capacity(BATCH);
        while self.receiver.recv_many(&mut batch, BATCH).await > 0 {
            save(&service, std::mem::take(&mut batch)).await;
            let dropped = self.dropped.swap(0, Ordering::Relaxed);
            if dropped > 0 {
                tracing::warn!(dropped, "too many errors at once; some were not stored");
            }
        }
    }
}

/// Logs problems as warnings: an error would be captured and saved again.
async fn save(service: &ServerErrorsService, batch: Vec<CapturedError>) {
    for attempt in 1..=SAVE_ATTEMPTS {
        match service.record(batch.clone()).await {
            Ok(()) => return,
            Err(error) => {
                tracing::warn!(attempt, %error, "could not store server errors");
                tokio::time::sleep(SAVE_PAUSE).await;
            }
        }
    }
    tracing::warn!(errors = batch.len(), "gave up storing server errors");
}

struct Capture {
    sender: mpsc::Sender<CapturedError>,
    dropped: Arc<AtomicU64>,
}

/// What an [`ORIGIN`] span says, kept with the span.
#[derive(Default, Clone)]
struct Origin {
    source: ServerErrorSource,
    id: String,
    method: String,
    route: String,
    kind: String,
}

impl Origin {
    fn caller(&self) -> Caller {
        if self.source == ServerErrorSource::Job {
            Caller {
                place: Some(self.kind.clone()),
                request_id: None,
            }
        } else {
            Caller {
                place: Some(format!("{} {}", self.method, self.route)),
                request_id: self.id.parse().ok(),
            }
        }
    }
}

/// The request or job something happens in.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Caller {
    /// `GET /admin/users/{user_id}`, or the kind of job.
    pub place: Option<String>,
    pub request_id: Option<Uuid>,
}

/// Of the code that calls this; empty outside of requests and jobs.
#[must_use]
pub fn caller() -> Caller {
    Span::current()
        .with_subscriber(|(id, dispatch)| {
            let span = dispatch.downcast_ref::<Registry>()?.span(id)?;
            span.scope()
                .find_map(|span| span.extensions().get::<Origin>().map(Origin::caller))
        })
        .flatten()
        .unwrap_or_default()
}

impl Visit for Origin {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.record_str(field, &format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "id" => value.clone_into(&mut self.id),
            "method" => value.clone_into(&mut self.method),
            "route" => value.clone_into(&mut self.route),
            "kind" => value.clone_into(&mut self.kind),
            _ => {}
        }
    }
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.record_str(field, &format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        let captured = &mut self.0;
        match field.name() {
            "message" => value.clone_into(&mut captured.event),
            "error" => captured.error = Some(value.to_owned()),
            "file" if captured.panic => value.clone_into(&mut captured.file),
            "line" if captured.panic => captured.line = value.parse().ok(),
            "backtrace" => captured.backtrace = Some(value.to_owned()),
            name => {
                let _ = writeln!(captured.context, "{name}={value}");
            }
        }
    }
}

struct Fields(CapturedError);

impl<S> Layer<S> for Capture
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &span::Id, ctx: Context<'_, S>) {
        if attrs.metadata().target() != ORIGIN {
            return;
        }
        let Some(span) = ctx.span(id) else { return };
        let mut origin = Origin {
            source: if span.name() == "job" {
                ServerErrorSource::Job
            } else {
                ServerErrorSource::Request
            },
            ..Origin::default()
        };
        attrs.record(&mut origin);
        span.extensions_mut().insert(origin);
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let metadata = event.metadata();
        if *metadata.level() != Level::ERROR {
            return;
        }
        let mut fields = Fields(CapturedError {
            occurred_at: Utc::now(),
            file: metadata.file().unwrap_or(metadata.target()).to_owned(),
            line: metadata.line(),
            panic: metadata.target() == PANIC,
            ..CapturedError::default()
        });
        event.record(&mut fields);
        let mut captured = fields.0;
        // The innermost span that has one.
        let origin = ctx.event_scope(event).and_then(|mut scope| {
            scope.find_map(|span| span.extensions().get::<Origin>().cloned())
        });
        if let Some(origin) = origin {
            captured.source = origin.source;
            let caller = origin.caller();
            captured.place = caller.place;
            captured.request_id = caller.request_id;
            if origin.source == ServerErrorSource::Job {
                let _ = writeln!(captured.context, "job={}", origin.id);
            }
        }
        if self.sender.try_send(captured).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `log` gets captured as.
    fn captured(log: impl FnOnce()) -> Vec<CapturedError> {
        let (capture, mut inbox) = capture();
        let output = fmt::layer().with_writer(std::io::sink);
        let subscriber = subscriber(EnvFilter::new("info"), capture, output);
        tracing::subscriber::with_default(subscriber, log);
        std::iter::from_fn(|| inbox.receiver.try_recv().ok()).collect()
    }

    #[test]
    fn errors_carry_their_request_and_fields() {
        let id = Uuid::from_u128(9);
        let errors = captured(|| {
            tracing::error!("before any request");
            request_span(id, "GET", "/admin/users/{user_id}").in_scope(|| {
                tracing::info!("fine");
                tracing::warn!("odd");
                tracing::info_span!("inner").in_scope(|| {
                    tracing::error!(error = %"pool timed out", attempt = 2, "request failed");
                });
            });
        });

        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].source, ServerErrorSource::Server);
        assert_eq!(errors[0].event, "before any request");
        assert_eq!(errors[0].request_id, None);
        let failed = &errors[1];
        assert_eq!(failed.source, ServerErrorSource::Request);
        assert_eq!(failed.place.as_deref(), Some("GET /admin/users/{user_id}"));
        assert_eq!(failed.request_id, Some(id));
        assert_eq!(failed.event, "request failed");
        assert_eq!(failed.error.as_deref(), Some("pool timed out"));
        assert_eq!(failed.context, "attempt=2\n");
        assert!(failed.file.ends_with("telemetry.rs"), "{}", failed.file);
        assert!(!failed.panic);
    }

    #[test]
    fn code_can_ask_which_request_or_job_it_runs_in() {
        let id = Uuid::from_u128(9);
        captured(|| {
            assert_eq!(caller(), Caller::default());
            request_span(id, "GET", "/faq").in_scope(|| {
                tracing::info_span!("inner").in_scope(|| {
                    assert_eq!(caller().place.as_deref(), Some("GET /faq"));
                    assert_eq!(caller().request_id, Some(id));
                });
            });
            job_span(id, "push.send").in_scope(|| {
                assert_eq!(caller().place.as_deref(), Some("push.send"));
                assert_eq!(caller().request_id, None);
            });
        });
    }

    #[test]
    fn an_error_right_after_a_query_is_not_lost() {
        let errors = captured(|| {
            // SQLx does this after every query.
            let _ = tracing::enabled!(target: "sqlx::query", Level::DEBUG);
            tracing::error!("one");
            tracing::error!("two");
        });

        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn job_errors_name_the_job() {
        let id = Uuid::from_u128(9);
        let errors = captured(|| {
            job_span(id, "push.send").in_scope(|| tracing::error!("job failed"));
        });

        assert_eq!(errors[0].source, ServerErrorSource::Job);
        assert_eq!(errors[0].place.as_deref(), Some("push.send"));
        assert_eq!(errors[0].context, format!("job={id}\n"));
        assert_eq!(errors[0].request_id, None);
    }

    #[test]
    fn a_panic_is_captured_where_it_happened() {
        let errors = captured(|| {
            // As `log_panic` reports it, without replacing the hook of the
            // test runner.
            tracing::error!(
                target: PANIC,
                error = "index out of bounds",
                file = Some("crates/a.rs"),
                line = Some(7_u32),
                backtrace = None::<&str>,
                "panicked"
            );
        });

        assert!(errors[0].panic);
        assert_eq!(errors[0].file, "crates/a.rs");
        assert_eq!(errors[0].line, Some(7));
        assert_eq!(errors[0].backtrace, None);
    }

    #[test]
    fn a_flood_is_counted_not_kept() {
        let (capture, mut inbox) = capture();
        let dropped = inbox.dropped.clone();
        let subscriber = tracing_subscriber::registry().with(capture);
        tracing::subscriber::with_default(subscriber, || {
            for _ in 0..CAPACITY + 3 {
                tracing::error!("again");
            }
        });

        assert_eq!(dropped.load(Ordering::Relaxed), 3);
        assert!(inbox.receiver.try_recv().is_ok());
    }
}
