use app_core::config::AppEnv;
use tracing_subscriber::{EnvFilter, fmt};

/// Logs to stdout: readable text in UAT, JSON lines in PROD for log shippers.
/// The level comes from `RUST_LOG` (default `info`).
pub fn init(env: AppEnv) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = fmt().with_env_filter(filter).with_target(false);
    if env.is_prod() {
        builder.json().init();
    } else {
        builder.init();
    }
}
