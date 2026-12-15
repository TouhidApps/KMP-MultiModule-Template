//! Promo banners (roadmap 2.4): the admin list, form, preview and end now,
//! the app API and click counting.

mod common;

use app_core::{clock::Clock, locale::Localized};
use app_domain::{
    app_status::Platform,
    auth::AdminStatus,
    banners::{Banner, BannerInput, Placement},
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

const IMAGE: &str = "https://cdn.example.com/pro.png";

/// A urlencoded banner form; `extra` adds fields such as `&link=…`.
fn form(title: &str, priority: &str, extra: &str) -> String {
    format!(
        "{}={}&{}={}&placement=home_top&priority={priority}&active=true&revision=1{extra}",
        encode("title[en]"),
        encode(title),
        encode("image_url[en]"),
        encode(IMAGE),
    )
}

fn input(title: &str, placement: Placement, priority: u8) -> BannerInput {
    BannerInput {
        title: Localized::new().with("en", title),
        image_url: Localized::new().with("en", IMAGE),
        link: String::new(),
        placement,
        priority,
        platforms: Vec::new(),
        starts_at: None,
        ends_at: None,
        active: true,
    }
}

async fn seed(app: &TestApp, inputs: Vec<BannerInput>) -> Vec<Banner> {
    let owner = app
        .fakes
        .add_admin("seed@example.com", AdminStatus::Active)
        .await
        .actor();
    let service = app.fakes.banners_service();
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
            "/admin/banners/new",
            &format!(
                "{}=Bad&{}=http%3A%2F%2Fx.png&placement=more&priority=500&link=ftp%3A%2F%2Fx&active=true",
                encode("title[en]"),
                encode("image_url[en]")
            ),
            Some(&cookie),
            true,
        )
        .await;
    let preview = app
        .post_form(
            "/admin/banners/preview",
            &form("Pro plan", "50", "&link=app%3Aplans%2Fpro"),
            Some(&cookie),
            true,
        )
        .await;
    let created = app
        .post_form(
            "/admin/banners/new",
            &form(
                "Pro plan",
                "70",
                "&link=app%3Aplans%2Fpro&platforms=android",
            ),
            Some(&cookie),
            true,
        )
        .await;
    let url = created.header("hx-redirect").unwrap().to_owned();
    let id = url.rsplit('/').next().unwrap().to_owned();
    app.api(
        Method::POST,
        &format!("/api/v1/banners/{id}/clicks"),
        None,
        None,
    )
    .await;
    let page = app.get(&url, Some(&cookie)).await;
    let saved = app
        .post_form(
            &format!("{url}/save"),
            &form("Pro plan, edited", "90", ""),
            Some(&cookie),
            true,
        )
        .await;
    let stale = app
        .post_form(
            &format!("{url}/save"),
            &form("Lost", "90", ""),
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
    assert!(refused.body.contains("Use a number from 0 to 100."));
    assert!(refused.body.contains("app:screen"), "the link problem");
    assert!(preview.body.contains(IMAGE));
    assert!(preview.body.contains("Opens the app screen plans/pro"));
    assert!(url.starts_with("/admin/banners/"));
    assert!(page.body.contains("1 click"));
    assert!(page.body.contains("Android"));
    assert!(page.body.contains("End now"));
    assert!(saved.body.contains("Saved."));
    assert!(saved.body.contains("value=\"90\""));
    assert!(stale.body.contains("Someone else saved this banner"));
    assert_eq!(ended.header("hx-redirect"), Some(url.as_str()));
    assert!(after_end.body.contains(">Ended<"));
    assert!(after_end.body.contains("1 click"), "edits keep the count");
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/banners"));
}

#[tokio::test]
async fn the_list_filters_by_status_and_placement_and_scrolls() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let later = app.fakes.clock.now() + Duration::days(1);
    let mut inputs: Vec<BannerInput> = (1..=26)
        .map(|n| input(&format!("Top {n:02}"), Placement::HomeTop, 10))
        .collect();
    inputs.push(input("More row", Placement::More, 10));
    inputs.push(BannerInput {
        starts_at: Some(later),
        ..input("Tomorrow", Placement::HomeFeed, 10)
    });
    seed(&app, inputs).await;

    let all = app.get("/admin/banners", Some(&cookie)).await;
    let more = app
        .get("/admin/banners?placement=more", Some(&cookie))
        .await;
    let scheduled = app
        .get("/admin/banners?status=scheduled", Some(&cookie))
        .await;
    let next = all
        .body
        .split("hx-get=\"")
        .find(|part| part.starts_with("/admin/banners/rows"))
        .and_then(|part| part.split('"').next())
        .unwrap()
        .replace("&amp;", "&");
    let second = app.htmx_get(&next, Some(&cookie)).await;

    assert!(all.body.contains("aria-current=\"page\">All places<"));
    assert!(more.body.contains("More row"));
    assert!(!more.body.contains("Top 01"));
    assert!(more.body.contains("aria-current=\"page\">More screen<"));
    assert!(scheduled.body.contains("Tomorrow"));
    assert!(!scheduled.body.contains("More row"));
    assert_eq!(second.status, StatusCode::OK);
    assert!(second.body.contains("Top 01") || second.body.contains("Top 02"));
    assert!(!second.body.contains("<html"), "a fragment");
}

/// A live "Top, low", a translated "Pro" with a web link, an iOS-only
/// banner in More with a screen link, and a hidden one.
async fn seed_for_the_app(app: &TestApp) -> Vec<Banner> {
    seed(
        app,
        vec![
            input("Top, low", Placement::HomeTop, 10),
            BannerInput {
                title: Localized::new().with("en", "Pro").with("bn", "প্রো"),
                image_url: Localized::new()
                    .with("en", IMAGE)
                    .with("bn", "https://cdn.example.com/pro-bn.png"),
                link: "https://example.com/pro".into(),
                ..input("", Placement::HomeTop, 90)
            },
            BannerInput {
                platforms: vec![Platform::Ios],
                link: "app:settings".into(),
                ..input("iOS more", Placement::More, 50)
            },
            BannerInput {
                active: false,
                ..input("Hidden", Placement::HomeTop, 100)
            },
        ],
    )
    .await
}

async fn get(app: &TestApp, uri: &str) -> common::TestResponse {
    app.api(Method::GET, uri, None, None).await
}

async fn click(app: &TestApp, id: &str) -> StatusCode {
    app.api(
        Method::POST,
        &format!("/api/v1/banners/{id}/clicks"),
        None,
        None,
    )
    .await
    .status
}

#[tokio::test]
async fn the_app_gets_live_banners_by_platform_placement_and_language() {
    let app = TestApp::new().await;
    seed_for_the_app(&app).await;

    let android = get(&app, "/api/v1/banners?platform=android&locale=bn").await;
    let ios_more = get(&app, "/api/v1/banners?platform=ios&placement=more").await;
    let bad = get(&app, "/api/v1/banners?placement=sidebar").await;

    assert_eq!(android.header("cache-control"), Some("public, max-age=60"));
    let items = android.json()["data"]["items"].as_array().unwrap().clone();
    let titles: Vec<&str> = items.iter().map(|i| i["title"].as_str().unwrap()).collect();
    assert_eq!(
        titles,
        ["প্রো", "Top, low"],
        "priority order; no iOS or hidden ones"
    );
    assert_eq!(items[0]["imageUrl"], "https://cdn.example.com/pro-bn.png");
    assert_eq!(items[0]["locale"], "bn");
    assert_eq!(items[0]["linkType"], "web");
    assert_eq!(items[0]["link"], "https://example.com/pro");
    assert_eq!(items[0]["placement"], "home_top");
    assert_eq!(items[1]["fallback"], true);
    assert_eq!(items[1]["linkType"], serde_json::Value::Null);
    let more_items = ios_more.json()["data"]["items"].as_array().unwrap().clone();
    assert_eq!(more_items.len(), 1);
    assert_eq!(more_items[0]["linkType"], "screen");
    assert_eq!(more_items[0]["link"], "settings");
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn clicks_count_on_live_banners_without_changing_the_etag() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let banners = seed_for_the_app(&app).await;
    let uri = "/api/v1/banners?platform=android&locale=bn";
    let tag = get(&app, uri).await.header("etag").unwrap().to_owned();
    let conditional = || {
        Request::builder()
            .uri(uri)
            .header(header::IF_NONE_MATCH, &tag)
            .body(Body::empty())
            .unwrap()
    };

    let counted = click(&app, &banners[1].id.to_string()).await;
    let hidden = click(&app, &banners[3].id.to_string()).await;
    let junk = click(&app, "not-a-uuid").await;
    let after_click = app.send(conditional()).await;
    app.post_form(
        &format!("/admin/banners/{}/end", banners[1].id),
        "",
        Some(&cookie),
        true,
    )
    .await;
    let after_end = app.send(conditional()).await;
    let ended = click(&app, &banners[1].id.to_string()).await;

    assert_eq!(counted, StatusCode::NO_CONTENT);
    assert_eq!(hidden, StatusCode::NOT_FOUND);
    assert_eq!(junk, StatusCode::NOT_FOUND);
    assert_eq!(
        ended,
        StatusCode::NOT_FOUND,
        "an ended banner counts no more"
    );
    assert_eq!(
        after_click.status,
        StatusCode::NOT_MODIFIED,
        "clicks don't change the ETag"
    );
    assert_eq!(after_end.status, StatusCode::OK, "ending a banner does");
    let stored = app
        .fakes
        .banners_service()
        .get(banners[1].id)
        .await
        .unwrap();
    assert_eq!(stored.clicks, 1);
}

#[tokio::test]
async fn viewers_read_but_change_nothing() {
    let app = TestApp::new().await;
    let banners = seed(&app, vec![input("Live", Placement::HomeTop, 1)]).await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let url = format!("/admin/banners/{}", banners[0].id);

    let list = app.get("/admin/banners", Some(&viewer)).await;
    let page = app.get(&url, Some(&viewer)).await;
    let new = app.get("/admin/banners/new", Some(&viewer)).await;
    let save = app
        .post_form(
            &format!("{url}/save"),
            &form("Changed", "1", ""),
            Some(&viewer),
            true,
        )
        .await;
    let end = app
        .post_form(&format!("{url}/end"), "", Some(&viewer), true)
        .await;

    assert_eq!(list.status, StatusCode::OK);
    assert!(list.body.contains("Live"));
    assert!(!list.body.contains("New banner"));
    assert!(page.body.contains("<fieldset disabled"));
    assert!(!page.body.contains("End now"));
    assert!(!page.body.contains("Delete banner"));
    assert_eq!(new.status, StatusCode::FORBIDDEN);
    assert_eq!(save.status, StatusCode::FORBIDDEN);
    assert_eq!(end.status, StatusCode::FORBIDDEN);
}
