//! Server error log (roadmap 5.2): request IDs and the admin pages.

mod common;

use app_core::clock::Clock;
use app_domain::server_errors::{CapturedError, ServerErrorRepository, ServerErrorSource};
use common::{TestApp, VIEWER_EMAIL};
use http::{Request, StatusCode};
use topcoat::router::Body;
use uuid::Uuid;

const REQUEST: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f";

async fn happen(app: &TestApp, error: &str, request: Option<&str>) {
    let report = CapturedError {
        occurred_at: app.fakes.clock.now(),
        source: ServerErrorSource::Request,
        place: Some("GET /admin/users/{user_id}".into()),
        request_id: request.map(|id| Uuid::parse_str(id).unwrap()),
        event: "request failed".into(),
        error: Some(error.into()),
        file: "crates/web/src/http/error.rs".into(),
        line: Some(22),
        panic: true,
        ..CapturedError::default()
    }
    .clean();
    let stored = app.fakes.server_errors.record(&[report], 10).await;
    assert!(stored.unwrap());
}

async fn error_url(app: &TestApp, cookie: &str) -> String {
    let list = app
        .get("/admin/server-errors?status=all", Some(cookie))
        .await;
    let start = list
        .body
        .find("/admin/server-errors/0")
        .expect("a link to the error");
    list.body[start..].split('"').next().unwrap().to_owned()
}

#[tokio::test]
async fn every_answer_has_a_request_id() {
    let app = TestApp::new().await;
    for uri in ["/", "/api/v1/app/status", "/no/such/page", "/admin"] {
        let answer = app.get(uri, None).await;
        let id = answer.header("x-request-id").expect(uri);
        assert!(Uuid::parse_str(id).is_ok(), "{uri}: {id}");
    }
    let sent = Request::builder()
        .uri("/api/v1/notices")
        .header("x-request-id", REQUEST)
        .body(Body::empty())
        .unwrap();
    let answer = app.send(sent).await;
    assert_eq!(answer.header("x-request-id"), Some(REQUEST));
}

#[tokio::test]
async fn admins_find_an_error_by_request_id_and_resolve_it() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    happen(&app, "no <b>row</b> for ada@example.com", Some(REQUEST)).await;
    happen(&app, "another", None).await;

    let found = app
        .htmx_get(
            &format!("/admin/server-errors/rows?status=open&q={REQUEST}"),
            Some(&cookie),
        )
        .await;
    assert!(
        found.body.contains("no &lt;b&gt;row&lt;/b&gt; for ***@***"),
        "{}",
        found.body
    );
    assert!(!found.body.contains("another"));

    let list = app.get("/admin/server-errors", Some(&cookie)).await;
    assert!(list.body.contains("Open (2)"), "{}", list.body);
    let url = error_url(&app, &cookie).await;
    let page = app.get(&url, Some(&cookie)).await;
    for text in [
        "GET /admin/users/{user_id}",
        "crates/web/src/http/error.rs:22",
        "RUST_BACKTRACE=1",
        "Errors per day",
    ] {
        assert!(page.body.contains(text), "{text}");
    }

    let form = "status=resolved";
    let resolved = app
        .post_form(&format!("{url}/status"), form, Some(&cookie), true)
        .await;
    assert!(resolved.body.contains("Open again"), "{}", resolved.body);
    let deleted = app
        .post_form(&format!("{url}/delete"), "", Some(&cookie), true)
        .await;
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/server-errors"));
    let gone = app.get(&url, Some(&cookie)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn viewers_read_and_others_see_nothing() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    app.add_admin_with_permissions("faq@example.com", &["faqs.view"])
        .await;
    happen(&app, "timeout", None).await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let other = app.sign_in_as("faq@example.com").await;

    let url = error_url(&app, &viewer).await;
    let page = app.get(&url, Some(&viewer)).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Delete error"));
    let refused = app
        .post_form(
            &format!("{url}/status"),
            "status=ignored",
            Some(&viewer),
            true,
        )
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let hidden = app.get("/admin/server-errors", Some(&other)).await;
    assert_eq!(hidden.status, StatusCode::FORBIDDEN);
}
