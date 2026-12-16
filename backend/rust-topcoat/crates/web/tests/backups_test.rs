//! Backups (roadmap 5.9): the admin page and the download.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

/// Where the download of the only backup is.
fn download_url(app: &TestApp) -> String {
    let id = app.fakes.backups.all()[0].id;
    format!("/admin/backups/{id}/download")
}

#[tokio::test]
async fn the_owner_starts_sees_and_downloads_a_backup() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let empty = app.get("/admin/backups", Some(&cookie)).await.body;
    for text in [
        "No backups yet.",
        "Back up now",
        "stored on this server",
        "pg_restore",
    ] {
        assert!(empty.contains(text), "{text}");
    }

    let create = |app: TestApp, cookie: String| async move {
        let answer = app
            .post_form("/admin/backups/create", "", Some(&cookie), true)
            .await;
        (app, cookie, answer.body)
    };
    let (app, cookie, first) = create(app, cookie).await;
    assert!(first.contains("starts in a few seconds"), "{first}");
    let (app, cookie, second) = create(app, cookie).await;
    assert!(second.contains("already waiting"), "{second}");

    app.backups.create().await.unwrap();
    let url = download_url(&app);
    let page = app.get("/admin/backups", Some(&cookie)).await.body;
    assert!(page.contains("Done") && page.contains(&url));
    let file = app.get(&url, Some(&cookie)).await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.bytes, app.fakes.backups.content());
    let name = file.header("content-disposition").unwrap();
    assert!(name.contains("filename=\"backup-") && name.ends_with(".dump\""));
    let length = file.header("content-length").unwrap();
    assert_eq!(length, file.bytes.len().to_string());
    let log = app.get("/admin/audit-logs", Some(&cookie)).await.body;
    assert!(log.contains("Downloaded a backup"));
}

#[tokio::test]
async fn others_see_the_list_but_never_the_copy() {
    let app = TestApp::new().await;
    app.backups.create().await.unwrap();
    let url = download_url(&app);
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let keys = ["backups.view", "backups.manage", "jobs.manage"];
    app.add_admin_with_permissions("ops@example.com", &keys)
        .await;
    let ops = app.sign_in_as("ops@example.com").await;

    for cookie in [&viewer, &ops] {
        let page = app.get("/admin/backups", Some(cookie)).await;
        assert!(page.body.contains("Done") && !page.body.contains("/download"));
        let refused = app.get(&url, Some(cookie)).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
    }
    let page = app.get("/admin/backups", Some(&viewer)).await;
    assert!(!page.body.contains("Back up now"));
    let refused = app
        .post_form("/admin/backups/create", "", Some(&viewer), true)
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn failures_are_explained_and_missing_copies_are_not_found() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.fakes.backups.fail(Some("<b>disk full</b>"));
    app.backups.create().await.unwrap_err();
    let rows = app.htmx_get("/admin/backups/rows", Some(&cookie)).await;
    assert!(rows.body.contains("&lt;b&gt;disk full"));
    assert!(!rows.body.contains("/download") && !rows.body.contains("<html"));
    let missing = app.get(&download_url(&app), Some(&cookie)).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}
