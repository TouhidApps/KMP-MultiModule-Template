//! Outgoing call log (roadmap 5.3): the admin page.

mod common;

use std::sync::Arc;

use app_core::clock::Clock;
use app_domain::outgoing_calls::{FinishedCall, Operation};
use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;
use uuid::Uuid;

const REQUEST: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f";

async fn call(app: &TestApp, operation: Operation, error: Option<&str>) {
    app.fakes.calls.record(FinishedCall {
        operation,
        started_at: app.fakes.clock.now(),
        duration_ms: 1_430,
        status: Some(if error.is_some() { 550 } else { 250 }),
        error: error.map(str::to_owned),
        place: Some("POST /auth/email-code".into()),
        request_id: error.map(|_| Uuid::parse_str(REQUEST).unwrap()),
    });
    let settings = Arc::new(app.fakes.settings_service());
    let service = app.fakes.outgoing_calls_service(settings);
    service.save_recorded().await.unwrap();
}

#[tokio::test]
async fn viewers_see_how_services_do_and_find_failures() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;
    let empty = app.get("/admin/outgoing-calls", Some(&cookie)).await;
    assert!(empty.body.contains("No calls in the last 24 hours."));

    call(&app, Operation::PushSend, None).await;
    call(&app, Operation::GoogleKeys, None).await;
    call(
        &app,
        Operation::EmailSend,
        Some("<b>full</b> ada@example.com"),
    )
    .await;

    let page = app.get("/admin/outgoing-calls", Some(&cookie)).await;
    for text in [
        "Firebase",
        "1 (100%)",
        "1.4\u{a0}s",
        "Failed 550",
        "&lt;b&gt;full&lt;/b&gt; ***@***",
        "POST /auth/email-code",
        &format!("/admin/server-errors?q={REQUEST}"),
    ] {
        assert!(page.body.contains(text), "{text}");
    }
    let rows = |query: &str| format!("/admin/outgoing-calls/rows?{query}");
    for (query, email, google) in [
        ("show=failed", true, false),
        ("provider=google", false, true),
        ("provider=&q=FULL", true, false),
        (&format!("q={REQUEST}"), true, false),
    ] {
        let found = app.htmx_get(&rows(query), Some(&cookie)).await;
        assert!(!found.body.contains("<html"));
        assert_eq!(found.body.contains("Send an email"), email, "{query}");
        assert_eq!(found.body.contains("Google sign-in"), google, "{query}");
    }
    let unknown = app.htmx_get(&rows("provider=x"), Some(&cookie)).await;
    assert!(unknown.status.is_client_error());
}

#[tokio::test]
async fn others_see_nothing() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("faq@example.com", &["faqs.view"])
        .await;
    let other = app.sign_in_as("faq@example.com").await;
    for uri in ["/admin/outgoing-calls", "/admin/outgoing-calls/rows"] {
        let hidden = app.get(uri, Some(&other)).await;
        assert_eq!(hidden.status, StatusCode::FORBIDDEN);
    }
}
