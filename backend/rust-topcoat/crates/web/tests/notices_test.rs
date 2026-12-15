//! Notices (roadmap 2.3): the admin list, form, preview and end now, and
//! the app API.

mod common;

use app_core::{clock::Clock, locale::Localized};
use app_domain::{
    app_status::Platform,
    auth::AdminStatus,
    notices::{Notice, NoticeInput, Severity},
};
use chrono::Duration;
use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode, header};
use topcoat::router::Body;

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_owned(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// A urlencoded notice form; `extra` adds fields such as `&ends_at=…`.
fn form(title: &str, severity: &str, extra: &str) -> String {
    format!(
        "{}={}&{}={}&severity={severity}&active=true&revision=1{extra}",
        encode("title[en]"),
        encode(title),
        encode("body[en]"),
        encode("Read **more**."),
    )
}

fn input(title: &str, severity: Severity) -> NoticeInput {
    NoticeInput {
        title: Localized::new().with("en", title),
        body: Localized::new().with("en", "Details."),
        image_url: String::new(),
        severity,
        platforms: Vec::new(),
        starts_at: None,
        ends_at: None,
        active: true,
    }
}

async fn seed(app: &TestApp, inputs: Vec<NoticeInput>) -> Vec<Notice> {
    let owner = app
        .fakes
        .add_admin("seed@example.com", AdminStatus::Active)
        .await
        .actor();
    let service = app.fakes.notices_service();
    let mut created = Vec::new();
    for input in inputs {
        created.push(service.create(&owner, input).await.unwrap());
    }
    created
}

#[tokio::test]
async fn an_admin_creates_previews_edits_ends_and_deletes() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let refused = app
        .post_form(
            "/admin/notices/new",
            &form("Bad dates", "info", "&image_url=http%3A%2F%2Fx.png&starts_at=2026-02-02T10%3A00&ends_at=2026-02-01T10%3A00"),
            Some(&cookie),
            true,
        )
        .await;
    let preview = app
        .post_form(
            "/admin/notices/preview",
            &form("Server down", "critical", ""),
            Some(&cookie),
            true,
        )
        .await;
    let created = app
        .post_form(
            "/admin/notices/new",
            &form(
                "Holiday hours",
                "warning",
                "&platforms=android&platforms=ios",
            ),
            Some(&cookie),
            true,
        )
        .await;
    let url = created.header("hx-redirect").unwrap().to_owned();
    let page = app.get(&url, Some(&cookie)).await;
    let saved = app
        .post_form(
            &format!("{url}/save"),
            &form("Holiday hours, updated", "warning", ""),
            Some(&cookie),
            true,
        )
        .await;
    let stale = app
        .post_form(
            &format!("{url}/save"),
            &form("Lost", "warning", ""),
            Some(&cookie),
            true,
        )
        .await;
    let ended = app
        .post_form(&format!("{url}/end"), "", Some(&cookie), true)
        .await;
    let after_end = app.get(&url, Some(&cookie)).await;
    let deleted = app
        .post_form(&format!("{url}/delete"), "", Some(&cookie), true)
        .await;

    assert!(
        refused
            .body
            .contains("Use an https:// address or an image from the media library.")
    );
    assert!(
        refused
            .body
            .contains("End after the start, or leave it empty.")
    );
    assert!(preview.body.contains("Server down"));
    assert!(preview.body.contains("<strong>more</strong>"));
    assert!(
        !preview.body.contains("Users can close it"),
        "critical: no close button"
    );
    assert!(url.starts_with("/admin/notices/"));
    assert!(page.body.contains("Android, iOS"));
    assert!(page.body.contains("End now"), "a live notice can be ended");
    assert!(saved.body.contains("Saved."));
    assert!(stale.body.contains("Someone else saved this notice"));
    assert_eq!(ended.header("hx-redirect"), Some(url.as_str()));
    assert!(after_end.body.contains(">Ended<"));
    assert!(!after_end.body.contains("End now"));
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/notices"));
}

#[tokio::test]
async fn the_list_has_status_tabs_and_scrolls() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let later = app.fakes.clock.now() + Duration::days(1);
    let mut inputs: Vec<NoticeInput> = (1..=26)
        .map(|n| input(&format!("Live {n:02}"), Severity::Info))
        .collect();
    inputs.push(NoticeInput {
        starts_at: Some(later),
        ..input("Next week", Severity::Warning)
    });
    seed(&app, inputs).await;

    let all = app.get("/admin/notices", Some(&cookie)).await;
    let scheduled = app
        .get("/admin/notices?status=scheduled", Some(&cookie))
        .await;
    let ended = app.get("/admin/notices?status=ended", Some(&cookie)).await;
    let next = all
        .body
        .split("hx-get=\"")
        .find(|part| part.starts_with("/admin/notices/rows"))
        .and_then(|part| part.split('"').next())
        .unwrap()
        .replace("&amp;", "&");
    let more = app.htmx_get(&next, Some(&cookie)).await;

    assert!(all.body.contains("aria-current=\"page\">All<"));
    assert!(scheduled.body.contains("Next week"));
    assert!(!scheduled.body.contains("Live 01"));
    assert!(scheduled.body.contains("aria-current=\"page\">Scheduled<"));
    assert!(ended.body.contains("No notices here."));
    assert_eq!(more.status, StatusCode::OK);
    assert!(
        more.body.contains("Live 01") || more.body.contains("Live 02"),
        "the second page"
    );
    assert!(!more.body.contains("<html"), "a fragment");
}

#[tokio::test]
async fn the_app_gets_live_notices_for_its_platform() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let notices = seed(
        &app,
        vec![
            NoticeInput {
                title: Localized::new()
                    .with("en", "Dark mode")
                    .with("bn", "ডার্ক মোড"),
                body: Localized::new()
                    .with("en", "Try it.")
                    .with("bn", "চেষ্টা করুন।"),
                image_url: "https://cdn.example.com/dark.png".into(),
                ..input("", Severity::Info)
            },
            input("Payments down", Severity::Critical),
            NoticeInput {
                platforms: vec![Platform::Ios],
                ..input("iOS only", Severity::Warning)
            },
            NoticeInput {
                active: false,
                ..input("Hidden", Severity::Critical)
            },
        ],
    )
    .await;

    let android = app
        .api(
            Method::GET,
            "/api/v1/notices?platform=android&locale=bn",
            None,
            None,
        )
        .await;
    let ios = app
        .api(Method::GET, "/api/v1/notices?platform=ios", None, None)
        .await;
    let bad = app
        .api(Method::GET, "/api/v1/notices?platform=symbian", None, None)
        .await;
    let tag = android.header("etag").unwrap().to_owned();
    let conditional = || {
        Request::builder()
            .uri("/api/v1/notices?platform=android&locale=bn")
            .header(header::IF_NONE_MATCH, &tag)
            .body(Body::empty())
            .unwrap()
    };
    let again = app.send(conditional()).await;
    app.post_form(
        &format!("/admin/notices/{}/end", notices[1].id),
        "",
        Some(&cookie),
        true,
    )
    .await;
    let after_end = app.send(conditional()).await;

    assert_eq!(android.header("cache-control"), Some("public, max-age=60"));
    let items = android.json()["data"]["items"].as_array().unwrap().clone();
    let titles: Vec<&str> = items.iter().map(|i| i["title"].as_str().unwrap()).collect();
    assert_eq!(
        titles,
        ["Payments down", "ডার্ক মোড"],
        "critical first; no iOS or hidden ones"
    );
    assert_eq!(items[0]["dismissible"], false);
    assert_eq!(items[0]["severity"], "critical");
    assert_eq!(items[0]["fallback"], true);
    assert_eq!(items[1]["locale"], "bn");
    assert_eq!(items[1]["imageUrl"], "https://cdn.example.com/dark.png");
    assert_eq!(items[1]["bodyHtml"], "<p>চেষ্টা করুন।</p>\n");
    assert_eq!(items[1]["endsAt"], serde_json::Value::Null);
    let ios_titles: Vec<String> = ios.json()["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ios_titles, ["Payments down", "iOS only", "Dark mode"]);
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(
        after_end.status,
        StatusCode::OK,
        "ending a notice changes the ETag"
    );
}

#[tokio::test]
async fn viewers_read_but_change_nothing() {
    let app = TestApp::new().await;
    let notices = seed(&app, vec![input("Live", Severity::Info)]).await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let url = format!("/admin/notices/{}", notices[0].id);

    let list = app.get("/admin/notices", Some(&viewer)).await;
    let page = app.get(&url, Some(&viewer)).await;
    let new = app.get("/admin/notices/new", Some(&viewer)).await;
    let save = app
        .post_form(
            &format!("{url}/save"),
            &form("Changed", "info", ""),
            Some(&viewer),
            true,
        )
        .await;
    let end = app
        .post_form(&format!("{url}/end"), "", Some(&viewer), true)
        .await;

    assert_eq!(list.status, StatusCode::OK);
    assert!(list.body.contains("Live"));
    assert!(!list.body.contains("New notice"));
    assert!(page.body.contains("<fieldset disabled"));
    assert!(!page.body.contains("End now"));
    assert!(!page.body.contains("Delete notice"));
    assert_eq!(new.status, StatusCode::FORBIDDEN);
    assert_eq!(save.status, StatusCode::FORBIDDEN);
    assert_eq!(end.status, StatusCode::FORBIDDEN);
}
