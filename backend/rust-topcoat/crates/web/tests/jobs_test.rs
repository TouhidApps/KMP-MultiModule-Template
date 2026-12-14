mod common;

use app_domain::jobs::{Enqueue, JobRepository, JobStatus, builtin::CLEANUP};
use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;
use uuid::Uuid;

async fn queue(app: &TestApp) -> Uuid {
    app.fakes
        .jobs_service()
        .enqueue(CLEANUP.kind, serde_json::Value::Null, Enqueue::default())
        .await
        .unwrap()
        .unwrap()
}

async fn failed(app: &TestApp) -> Uuid {
    let id = queue(app).await;
    app.fakes
        .jobs
        .fail(id, chrono::Utc::now(), "provider timed out", None)
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn the_jobs_page_shows_counts_schedules_and_jobs() {
    let app = TestApp::new().await;
    failed(&app).await;
    let cookie = app.sign_in().await;

    let response = app.get("/admin/jobs", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    for text in [
        "Background jobs",
        "Failed",
        "Delete old finished jobs",
        "Delete expired sessions and codes",
        "provider timed out",
        r#"id="job-rows""#,
        r#"id="jobs-notice""#,
        "Finished ",
        "Run now",
        "Retry",
    ] {
        assert!(response.body.contains(text), "missing {text}");
    }
}

#[tokio::test]
async fn the_list_filters_by_status() {
    let app = TestApp::new().await;
    failed(&app).await;
    let waiting = queue(&app).await;
    let cookie = app.sign_in().await;

    let response = app
        .htmx_get("/admin/jobs/rows?status=dead", Some(&cookie))
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("provider timed out"));
    assert!(!response.body.contains(&waiting.to_string()));
    assert!(!response.body.contains("<html"));
}

#[tokio::test]
async fn admins_retry_and_cancel_jobs() {
    let app = TestApp::new().await;
    let dead = failed(&app).await;
    let waiting = queue(&app).await;
    let cookie = app.sign_in().await;

    let retried = app
        .post_form(
            &format!("/admin/jobs/{dead}/retry"),
            "",
            Some(&cookie),
            true,
        )
        .await;
    let cancelled = app
        .post_form(
            &format!("/admin/jobs/{waiting}/cancel"),
            "",
            Some(&cookie),
            true,
        )
        .await;
    let twice = app
        .post_form(
            &format!("/admin/jobs/{waiting}/cancel"),
            "",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(retried.header("hx-redirect"), Some("/admin/jobs"));
    assert_eq!(cancelled.header("hx-redirect"), Some("/admin/jobs"));
    assert_eq!(twice.status, StatusCode::OK);
    assert!(
        twice
            .body
            .contains("Only jobs that have not started can be cancelled.")
    );
    assert_eq!(twice.header("hx-redirect"), None, "stays on the page");
    let jobs = &app.fakes.jobs;
    assert_eq!(
        jobs.find(dead).await.unwrap().unwrap().status,
        JobStatus::Queued
    );
    assert_eq!(
        jobs.find(waiting).await.unwrap().unwrap().status,
        JobStatus::Cancelled
    );
}

#[tokio::test]
async fn schedules_can_be_run_now_and_paused() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let run = app
        .post_form("/admin/jobs/run", "kind=jobs.cleanup", Some(&cookie), true)
        .await;
    let again = app
        .post_form("/admin/jobs/run", "kind=jobs.cleanup", Some(&cookie), true)
        .await;
    let pause = app
        .post_form(
            "/admin/jobs/schedule",
            "kind=jobs.cleanup&enabled=false",
            Some(&cookie),
            true,
        )
        .await;
    let page = app.get("/admin/jobs", Some(&cookie)).await;

    assert_eq!(run.header("hx-redirect"), Some("/admin/jobs"));
    assert!(
        again.body.contains("already waiting or running"),
        "{}",
        again.body
    );
    assert_eq!(pause.header("hx-redirect"), Some("/admin/jobs"));
    assert!(page.body.contains("Paused"));
    assert!(page.body.contains("Resume"));
}

#[tokio::test]
async fn viewers_see_jobs_but_cannot_change_them() {
    let app = TestApp::new().await;
    let dead = failed(&app).await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get("/admin/jobs", Some(&cookie)).await;
    let retry = app
        .post_form(
            &format!("/admin/jobs/{dead}/retry"),
            "",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Run now"));
    assert!(!page.body.contains(">Retry<"));
    assert_eq!(retry.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admins_without_the_permission_cannot_open_jobs() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("users@example.com", &["users.view"])
        .await;
    let cookie = app.sign_in_as("users@example.com").await;

    let response = app.get("/admin/jobs", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}
