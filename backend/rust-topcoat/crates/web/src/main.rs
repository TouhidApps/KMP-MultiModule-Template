//! Server entry point: config → logging → database → migrations → serve.

use std::time::Duration;

use app_core::config::Config;
use app_infrastructure::{
    db,
    postgres::{PgOneTimeTokenRepository, PgSessionRepository},
    telemetry,
};
use app_web::{AppState, router};

const CLEANUP_INTERVAL: Duration = Duration::from_hours(1);

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        // Logging may not be set up yet, so also print to stderr.
        eprintln!("server failed: {error}");
        tracing::error!(%error, "server failed");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    telemetry::init(config.env);
    tracing::info!(env = %config.env, "starting");

    let pool = db::connect(&config).await?;
    db::migrate(&pool).await?;

    let state = AppState::postgres(&config, &pool)?;
    if let Some(seed) = &config.seed_admin
        && state.auth.ensure_seed_admin(seed).await?
    {
        tracing::info!(email = %seed.email, "created the first admin");
    }

    tokio::spawn(clean_up_expired(
        PgSessionRepository::new(pool.clone()),
        PgOneTimeTokenRepository::new(pool),
    ));

    // Reads HOST and PORT (default 127.0.0.1:3000).
    topcoat::start(router(state)).await?;
    Ok(())
}

/// Expired sessions, codes and links are already rejected on use; this only
/// keeps the tables small.
async fn clean_up_expired(sessions: PgSessionRepository, tokens: PgOneTimeTokenRepository) {
    let mut interval = tokio::time::interval(CLEANUP_INTERVAL);
    loop {
        interval.tick().await;
        let now = chrono::Utc::now();
        match sessions.delete_expired(now).await {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "removed expired admin sessions"),
            Err(error) => tracing::warn!(%error, "could not remove expired sessions"),
        }
        match tokens.delete_expired(now).await {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "removed expired codes and links"),
            Err(error) => tracing::warn!(%error, "could not remove expired codes and links"),
        }
    }
}
