//! Server entry point: config → logging → database → migrations → jobs → serve.

use app_core::config::Config;
use app_infrastructure::{db, outgoing, telemetry};
use app_web::{AppState, jobs, landing_cache, router_behind};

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
    let errors = telemetry::init(config.env);
    tracing::info!(env = %config.env, "starting");

    let pool = db::connect(&config).await?;
    db::migrate(&pool).await?;

    let state = AppState::postgres(&config, &pool)?;
    tokio::spawn(errors.save_to(state.server_errors.clone()));
    tokio::spawn(outgoing::save_to(state.outgoing_calls.clone()));
    tokio::spawn(jobs::save_web_counts(state.web_analytics.clone()));
    tokio::spawn(jobs::save_api_calls(state.rate_limits.clone()));
    if let Some(seed) = &config.seed_admin
        && state.auth.ensure_seed_admin(seed).await?
    {
        tracing::info!(email = %seed.email, "created the first admin");
    }

    // Expired sessions and codes are cleaned by the scheduled
    // `admins.cleanup_sessions` job (docs/features/jobs.md).
    let (runner, scheduler) = jobs::postgres(&pool, &state);
    jobs::spawn(&runner, scheduler, config.job_workers);

    let landing = state.landing_cache.clone();
    let locales = state.site.locales.clone();
    let site = router_behind(state, &config.trusted_proxies);
    // `/` and `/{language}` are rendered now and kept up to date (docs/features/landing-page.md).
    tokio::spawn(landing_cache::keep_fresh(landing, site.clone(), locales));
    // Reads HOST and PORT (default 127.0.0.1:3000).
    topcoat::start(site).await?;
    Ok(())
}
