//! Runs the admin panel on in-memory data: no PostgreSQL needed.
//! Handy for UI work. Data is lost on restart. Emails (sign-in codes, reset
//! links) are printed to the terminal.
//!
//! ```sh
//! cargo run -p app-web --example preview
//! # open http://127.0.0.1:3000 and sign in with owner@example.com / preview-password
//! ```

use std::sync::Arc;

use app_core::{
    clock::Clock,
    config::{AppEnv, Secret, SeedAdmin},
};
use app_domain::{
    access::BuiltinRole,
    auth::{AdminRepository, AdminStatus},
    jobs::{Enqueue, JobRepository, builtin},
    registry::job_catalog,
    testing::InMemory,
};
use app_infrastructure::{mail::LogMailer, telemetry};
use app_web::{
    AppState, router,
    state::{Features, HealthCheck},
};
use async_trait::async_trait;

struct AlwaysHealthy;

#[async_trait]
impl HealthCheck for AlwaysHealthy {
    async fn is_healthy(&self) -> bool {
        true
    }
}

#[tokio::main]
async fn main() {
    telemetry::init(AppEnv::Uat);
    let mut fakes = InMemory::new();
    fakes.site.app_name = "KMP.BD".into();
    for index in 1..=80 {
        let name = format!("Demo User {index}");
        fakes.add_user(
            &format!("user{index}@example.com"),
            (index % 3 != 0).then_some(name.as_str()),
        );
    }

    let mut deps = fakes.auth_deps();
    deps.mailer = Arc::new(LogMailer);
    let features = Features {
        users: Arc::new(fakes.users_service()),
        app_status: Arc::new(fakes.app_status_service()),
        settings: Arc::new(fakes.settings_service()),
        files: Arc::new(fakes.files_service()),
        jobs: Arc::new(fakes.jobs_service()),
        two_factor: fakes.two_factor.clone(),
        accounts: Arc::new(fakes.account_service()),
        health: Arc::new(AlwaysHealthy),
    };
    let state = AppState::new(AppEnv::Uat, deps, features).expect("state");
    state
        .auth
        .ensure_seed_admin(&SeedAdmin {
            email: "owner@example.com".into(),
            password: Secret::new("preview-password"),
        })
        .await
        .expect("seed admin");
    // Added after the seed, which only runs while no admin exists. A pending
    // registration, like one from /auth/register: a viewer waiting for approval.
    let pending = fakes
        .add_admin_with_role("pending@example.com", BuiltinRole::Viewer)
        .await;
    fakes
        .admins
        .set_status(pending.id, AdminStatus::Pending)
        .await
        .expect("in-memory");

    seed_jobs(&fakes).await;

    println!("Preview on http://127.0.0.1:3000 (owner@example.com / preview-password)");
    topcoat::start(router(state)).await.expect("server");
}

/// Planned schedules and one job in each state, for `/admin/jobs`. The
/// preview runs no workers: its clock stands still.
async fn seed_jobs(fakes: &InMemory) {
    fakes
        .scheduler(Arc::new(job_catalog()))
        .tick()
        .await
        .expect("in-memory");
    let jobs = fakes.jobs_service();
    let queue = |kind: &'static str, delay: Option<chrono::Duration>| {
        let jobs = &jobs;
        async move {
            jobs.enqueue(
                kind,
                serde_json::Value::Null,
                Enqueue {
                    delay,
                    unique_key: None,
                },
            )
            .await
            .expect("in-memory")
            .expect("queued")
        }
    };
    queue(builtin::CLEANUP.kind, None).await;
    let runner = fakes.job_runner(app_web::jobs::handlers(app_web::jobs::HandlerDeps {
        jobs: fakes.jobs.clone(),
        sessions: fakes.sessions.clone(),
        tokens: fakes.tokens.clone(),
        app_tokens: fakes.app_tokens.clone(),
        app_codes: fakes.app_codes.clone(),
        clock: fakes.clock(),
    }));
    runner.run_once(10).await.expect("in-memory");
    let failed = queue(builtin::SESSIONS_CLEANUP.kind, None).await;
    fakes
        .jobs
        .fail(
            failed,
            fakes.clock.now(),
            "Demo: the database did not answer in time.",
            None,
        )
        .await
        .expect("in-memory");
    queue(
        builtin::SESSIONS_CLEANUP.kind,
        Some(chrono::Duration::hours(1)),
    )
    .await;
}
