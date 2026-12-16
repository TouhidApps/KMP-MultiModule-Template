//! System health (roadmap 5.8): the admin page.

mod common;

use app_domain::shared::ServiceState;
use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

#[tokio::test]
async fn viewers_see_the_server_the_database_and_the_jobs() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get("/admin/system-health", Some(&cookie)).await;
    assert_eq!(page.status, StatusCode::OK);
    for text in [
        "No problems found",
        env!("CARGO_PKG_VERSION"),
        "audit_logs",
        "PostgreSQL 17.2",
        "2 of 10",
        "Last backup",
        "hx-get=\"/admin/system-health/services\"",
        "href=\"/admin/jobs\"",
    ] {
        assert!(page.body.contains(text), "{text}");
    }
    assert!(
        !page.body.contains("smtp.example.com"),
        "services are checked after the page"
    );
}

#[tokio::test]
async fn problems_are_on_top() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.fakes.system.change(|_, queue| queue.failed_today = 2);
    let page = app.get("/admin/system-health", Some(&cookie)).await;
    assert!(page.body.contains("2 jobs failed"));
    assert!(!page.body.contains("No problems found"));
}

#[tokio::test]
async fn the_services_come_as_a_fragment() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let failed = ServiceState::Failed("<b>refused</b>".into());
    app.fakes.system.set_service("Firebase", failed);
    let off = ServiceState::Off("Not set up.".into());
    app.fakes.system.set_service("File storage", off);

    let fragment = app
        .htmx_get("/admin/system-health/services", Some(&cookie))
        .await
        .body;
    for text in [
        "Email",
        "Working",
        "smtp.example.com",
        "Failed",
        "&lt;b&gt;refused&lt;/b&gt;",
        "Off",
        "Not set up.",
        "Check again",
    ] {
        assert!(fragment.contains(text), "{text}");
    }
    assert!(!fragment.contains("<html"));
}

#[tokio::test]
async fn the_page_needs_its_permission() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("users@example.com", &["users.view"])
        .await;
    let cookie = app.sign_in_as("users@example.com").await;
    for uri in ["/admin/system-health", "/admin/system-health/services"] {
        let refused = app.get(uri, Some(&cookie)).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{uri}");
    }
}
