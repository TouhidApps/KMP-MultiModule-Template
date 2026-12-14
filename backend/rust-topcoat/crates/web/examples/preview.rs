//! Runs the admin panel on in-memory data: no PostgreSQL needed.
//! Handy for UI work. Data is lost on restart. Emails (sign-in codes, reset
//! links) are printed to the terminal.
//!
//! ```sh
//! cargo run -p app-web --example preview
//! # open http://127.0.0.1:3000 and sign in with owner@example.com / preview-password
//! ```

use std::sync::Arc;

use app_core::config::{AppEnv, Secret, SeedAdmin};
use app_domain::{
    access::BuiltinRole,
    auth::{AdminRepository, AdminStatus},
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

    println!("Preview on http://127.0.0.1:3000 (owner@example.com / preview-password)");
    topcoat::start(router(state)).await.expect("server");
}
