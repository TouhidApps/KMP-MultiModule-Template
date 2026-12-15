//! Push notifications (roadmap 3.1): the admin pages, test send, sending
//! and its stats, and the app's events API.

mod common;

use app_domain::{
    app_status::Platform,
    devices::DeviceCheckIn,
    push::{PushStatus, SenderMode},
};
use common::{TestApp, VIEWER_EMAIL};
use http::{Method, StatusCode};
use serde_json::json;
use uuid::Uuid;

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

/// A urlencoded push form; `extra` adds fields such as `&platforms=ios`.
/// Without an `action` in `extra`, a tap opens the notification list.
fn form(title: &str, extra: &str) -> String {
    format!(
        "{}={}&{}={}&revision=1{action}{extra}",
        encode("title[en]"),
        encode(title),
        encode("body[en]"),
        encode("Half price on Pro, today only."),
        action = if extra.contains("action=") {
            ""
        } else {
            "&action=default"
        },
    )
}

/// A phone with notifications on; returns its installation id.
async fn phone(app: &TestApp, platform: Platform, token: &str, user: Option<Uuid>) -> Uuid {
    install(app, platform, token, user, false).await
}

/// A phone with notifications on, from a test build or not.
async fn install(
    app: &TestApp,
    platform: Platform,
    token: &str,
    user: Option<Uuid>,
    test_build: bool,
) -> Uuid {
    let installation_id = Uuid::now_v7();
    app.fakes
        .devices_service()
        .check_in(
            DeviceCheckIn {
                installation_id,
                platform,
                app_version: "1.0.0".into(),
                build: 1,
                os_version: None,
                model: None,
                locale: Some("en-US".into()),
                push_token: Some(token.into()),
                test_build,
            },
            user,
        )
        .await
        .unwrap();
    installation_id
}

fn id_of(url: &str) -> Uuid {
    url.rsplit('/').next().unwrap().parse().unwrap()
}

/// Writes a push through the form; returns its page's URL.
async fn create(app: &TestApp, cookie: &str, extra: &str) -> String {
    let created = app
        .post_form(
            "/admin/push/new",
            &form("Eid offer", extra),
            Some(cookie),
            true,
        )
        .await;
    created.header("hx-redirect").expect("created").to_owned()
}

#[tokio::test]
async fn an_admin_writes_previews_and_tests_a_push() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let user = app.fakes.add_user("tester@example.com", None);
    phone(&app, Platform::Android, "tester-phone", Some(user.id)).await;
    phone(&app, Platform::Ios, "i-1", None).await;

    let refused = app
        .post_form(
            "/admin/push/new",
            &format!(
                "{}=&action=web_url&url=http%3A%2F%2Fx.com&revision=1",
                encode("title[en]")
            ),
            Some(&cookie),
            true,
        )
        .await;
    let preview = app
        .post_form(
            "/admin/push/preview",
            &form("Eid offer", ""),
            Some(&cookie),
            true,
        )
        .await;
    let audience = app
        .post_form(
            "/admin/push/audience",
            &form("Eid offer", "&platforms=ios"),
            Some(&cookie),
            true,
        )
        .await;
    let url = create(
        &app,
        &cookie,
        "&action=deeplink&screen=notice_details&param=42",
    )
    .await;
    let draft = app.get(&url, Some(&cookie)).await;
    let test_send = app
        .post_form(
            &format!("{url}/test"),
            "test_email=Tester%40example.com",
            Some(&cookie),
            true,
        )
        .await;
    let unknown = app
        .post_form(
            &format!("{url}/test"),
            "test_email=nobody%40example.com",
            Some(&cookie),
            true,
        )
        .await;
    let after_test = app.fakes.push_service().get(id_of(&url)).await.unwrap();

    assert!(refused.body.contains("Enter the English text."));
    assert!(refused.body.contains("Enter an https:// address."));
    assert!(preview.body.contains("Eid offer"));
    assert!(
        preview.body.contains("KMP.BD"),
        "the app's name, as a phone shows it"
    );
    assert_eq!(audience.body.trim(), "Reaches 1 device now.");
    assert!(
        draft.body.contains("Opens One notice (42)"),
        "{}",
        draft.body
    );
    assert!(draft.body.contains("Send now"));
    assert!(draft.body.contains("(2 devices now)"));
    assert!(
        test_send.body.contains("Sent to 1 of 1 device."),
        "{}",
        test_send.body
    );
    assert!(unknown.body.contains("No app user"), "{}", unknown.body);
    let tokens: Vec<String> = app
        .fakes
        .push_sender
        .sent()
        .into_iter()
        .map(|m| m.token)
        .collect();
    assert_eq!(tokens, ["tester-phone"]);
    assert_eq!(
        after_test.status,
        PushStatus::Draft,
        "a test send changes nothing"
    );
    assert_eq!(after_test.stats.total.targeted, 0, "and counts nothing");
}

#[tokio::test]
async fn a_sent_push_shows_what_arrived_and_what_was_opened() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let android = phone(&app, Platform::Android, "a-1", None).await;
    phone(&app, Platform::Android, "a-2", None).await;
    phone(&app, Platform::Ios, "i-1", None).await;
    let url = create(&app, &cookie, "").await;
    let id = id_of(&url);

    let sent = app
        .post_form(&format!("{url}/send"), "revision=1", Some(&cookie), true)
        .await;
    app.fakes.push_service().run_send(id).await.unwrap();
    let events = app
        .api(
            Method::POST,
            "/api/v1/push/events",
            Some(&json!({
                "installationId": android,
                "events": [
                    {"pushId": id, "event": "received", "occurredAt": "2026-01-01T10:00:00Z"},
                    {"pushId": id, "event": "opened", "source": "tray"},
                    {"pushId": id, "event": "dismissed"}
                ]
            })),
            None,
        )
        .await;
    let results = app.get(&url, Some(&cookie)).await;
    let list = app.get("/admin/push?status=sent", Some(&cookie)).await;

    assert_eq!(sent.header("hx-redirect"), Some(url.as_str()));
    assert_eq!(app.fakes.push_sender.sent().len(), 3);
    assert_eq!(events.status, StatusCode::OK);
    assert_eq!(
        events.json()["data"]["counted"],
        2,
        "unknown names are skipped"
    );
    assert!(results.body.contains(">Sent<"));
    assert!(results.body.contains("Open rate"));
    assert!(results.body.contains("33%"), "1 of 3 opened");
    assert!(results.body.contains("50%"), "1 of 2 on Android");
    assert!(!results.body.contains("Send now"));
    assert!(!results.body.contains("Delete draft"), "sent pushes stay");
    assert!(list.body.contains("Sent 3 · opened 1 (33%)"));
}

#[tokio::test]
async fn scheduled_pushes_can_be_moved_back_to_drafts_and_copied() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    phone(&app, Platform::Ios, "i-1", None).await;

    let url = create(&app, &cookie, "&scheduled_at=2099-01-01T09%3A30").await;
    let draft = app.get(&url, Some(&cookie)).await;
    app.post_form(&format!("{url}/send"), "revision=1", Some(&cookie), true)
        .await;
    let scheduled = app.get(&url, Some(&cookie)).await;
    let unscheduled = app
        .post_form(&format!("{url}/unschedule"), "", Some(&cookie), true)
        .await;
    let copied = app
        .post_form(&format!("{url}/duplicate"), "", Some(&cookie), true)
        .await;
    let copy_url = copied.header("hx-redirect").unwrap().to_owned();
    let deleted = app
        .post_form(&format!("{copy_url}/delete"), "", Some(&cookie), true)
        .await;

    assert!(draft.body.contains("Schedule for 2099-01-01 09:30 UTC"));
    assert!(scheduled.body.contains(">Scheduled<"));
    assert!(scheduled.body.contains("Unschedule"));
    assert_eq!(unscheduled.header("hx-redirect"), Some(url.as_str()));
    let push = app.fakes.push_service().get(id_of(&url)).await.unwrap();
    assert_eq!(push.status, PushStatus::Draft);
    assert_ne!(copy_url, url);
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/push"));
    assert_eq!(app.fakes.push_sender.sent().len(), 0);
}

#[tokio::test]
async fn without_firebase_the_page_says_so_and_prod_cannot_send() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    phone(&app, Platform::Android, "a-1", None).await;
    let created = app
        .post_form("/admin/push/new", &form("Hello", ""), Some(&cookie), true)
        .await;
    let url = created.header("hx-redirect").unwrap().to_owned();

    app.fakes.push_sender.set_mode(SenderMode::LogOnly);
    let uat = app.get("/admin/push", Some(&cookie)).await;
    app.fakes.push_sender.set_mode(SenderMode::Off);
    let prod = app.get(&url, Some(&cookie)).await;
    let refused = app
        .post_form(&format!("{url}/send"), "revision=1", Some(&cookie), true)
        .await;

    assert!(uat.body.contains("written to the server log"));
    assert!(prod.body.contains("Push is not set up"));
    assert!(refused.body.contains("not set up"), "{}", refused.body);
    assert_eq!(app.fakes.push_sender.sent().len(), 0);
}

#[tokio::test]
async fn viewers_see_pushes_but_cannot_send() {
    let app = TestApp::new().await;
    let owner = app.sign_in().await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let created = app
        .post_form("/admin/push/new", &form("Hello", ""), Some(&owner), true)
        .await;
    let url = created.header("hx-redirect").unwrap().to_owned();

    let list = app.get("/admin/push", Some(&viewer)).await;
    let page = app.get(&url, Some(&viewer)).await;
    let new = app.get("/admin/push/new", Some(&viewer)).await;
    let send = app
        .post_form(&format!("{url}/send"), "revision=1", Some(&viewer), true)
        .await;

    assert_eq!(list.status, StatusCode::OK);
    assert!(!list.body.contains("New push"));
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Send now"));
    assert!(!page.body.contains("Test send"));
    assert_eq!(new.status, StatusCode::FORBIDDEN);
    assert_eq!(send.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_events_api_refuses_bad_batches() {
    let app = TestApp::new().await;
    let event = json!({"pushId": Uuid::now_v7(), "event": "opened"});

    let broken = app
        .api(
            Method::POST,
            "/api/v1/push/events",
            Some(&json!({"events": []})),
            None,
        )
        .await;
    let too_many = app
        .api(
            Method::POST,
            "/api/v1/push/events",
            Some(&json!({"installationId": Uuid::now_v7(), "events": vec![event; 51]})),
            None,
        )
        .await;

    assert_eq!(broken.status, StatusCode::BAD_REQUEST);
    assert_eq!(too_many.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(too_many.body.contains("at most 50"));
}

#[tokio::test]
async fn test_devices_get_test_sends() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let url = create(&app, &cookie, "").await;
    let none_yet = app
        .post_form(
            &format!("{url}/test"),
            "test_target=test_all",
            Some(&cookie),
            true,
        )
        .await;
    install(&app, Platform::Android, "uat-android", None, true).await;
    install(&app, Platform::Ios, "uat-iphone", None, true).await;
    phone(&app, Platform::Android, "customer", None).await;

    let page = app.get(&url, Some(&cookie)).await;
    let ios = app
        .post_form(
            &format!("{url}/test"),
            "test_target=test_ios",
            Some(&cookie),
            true,
        )
        .await;
    let all = app
        .post_form(
            &format!("{url}/test"),
            "test_target=test_all",
            Some(&cookie),
            true,
        )
        .await;

    assert!(
        none_yet.body.contains("No test device"),
        "{}",
        none_yet.body
    );
    assert!(page.body.contains("All test devices"), "{}", page.body);
    assert!(page.body.contains("One app user"));
    assert!(ios.body.contains("Sent to 1 of 1 device."), "{}", ios.body);
    assert!(all.body.contains("Sent to 2 of 2 devices."), "{}", all.body);
    let mut tokens: Vec<String> = app
        .fakes
        .push_sender
        .sent()
        .into_iter()
        .map(|m| m.token)
        .collect();
    tokens.sort();
    assert_eq!(tokens, ["uat-android", "uat-iphone", "uat-iphone"]);
    let push = app.fakes.push_service().get(id_of(&url)).await.unwrap();
    assert_eq!(push.stats.total.targeted, 0, "tests count nothing");
}
