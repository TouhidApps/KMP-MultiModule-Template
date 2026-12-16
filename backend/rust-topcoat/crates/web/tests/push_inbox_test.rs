//! `/api/v1/push/inbox` (roadmap 3.3): the app's notification list, the
//! unread count for its badge, and marking notifications read.

mod common;

use app_core::locale::Localized;
use app_domain::{auth::AdminRepository, push::PushInput, shared::Email};
use common::{ADMIN_EMAIL, TestApp, TestResponse};
use http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use topcoat::router::Body;
use uuid::Uuid;

/// A media library path.
const IMAGE: &str = "/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.png";

/// An inbox call as the app makes it.
async fn call(
    app: &TestApp,
    method: Method,
    path: &str,
    installation: Option<&str>,
    bearer: Option<&str>,
    body: Option<Value>,
) -> TestResponse {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api/v1/push/inbox{path}"));
    if let Some(id) = installation {
        request = request.header("X-Installation-Id", id);
    }
    if let Some(token) = bearer {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = body.map_or_else(Body::empty, |json| Body::from(json.to_string()));
    app.send(request.body(body).unwrap()).await
}

async fn register(app: &TestApp, email: &str) -> String {
    let response = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": email, "password": "app password 1"})),
            None,
        )
        .await;
    response.json()["data"]["accessToken"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn check_in(app: &TestApp, installation: Uuid, bearer: Option<&str>) {
    let response = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&json!({
                "installationId": installation,
                "platform": "android",
                "appVersion": "1.2.0",
                "build": 12,
                "pushToken": format!("token-{installation}"),
            })),
            bearer,
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
}

/// Sends a push that opens notice 42; `user_email` empty for everyone.
async fn send(app: &TestApp, title: (&str, &str), user_email: &str) -> String {
    let owner = app
        .fakes
        .admins
        .find_by_email(&Email::parse(ADMIN_EMAIL).unwrap())
        .await
        .unwrap()
        .unwrap()
        .actor();
    let service = app.fakes.push_service();
    let push = service
        .create(
            &owner,
            PushInput {
                title: Localized::new().with("en", title.0).with("bn", title.1),
                body: Localized::new().with("en", "Half price today."),
                image_url: IMAGE.into(),
                action: "deeplink".into(),
                screen: "notice_details".into(),
                param: "42".into(),
                user_email: user_email.into(),
                ..PushInput::default()
            },
        )
        .await
        .unwrap();
    service.send(&owner, push.id, push.revision).await.unwrap();
    service.run_send(push.id).await.unwrap();
    app.fakes.clock.advance(chrono::Duration::minutes(1));
    push.id.to_string()
}

#[tokio::test]
async fn the_app_lists_its_pushes_and_marks_them_read() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;
    let phone = Uuid::now_v7();
    check_in(&app, phone, Some(&token)).await;
    let first = send(&app, ("Eid offer", "ঈদ অফার"), "").await;
    let second = send(&app, ("For you", "আপনার জন্য"), "ada@example.com").await;
    let phone = phone.to_string();
    let me = (Some(phone.as_str()), Some(token.as_str()));

    let list = call(&app, Method::GET, "?locale=bn", me.0, me.1, None).await;
    let badge = call(&app, Method::GET, "/unread", me.0, me.1, None).await;
    let read = call(
        &app,
        Method::POST,
        "/read",
        me.0,
        me.1,
        Some(json!({"pushIds": [first]})),
    )
    .await;
    let after = call(&app, Method::GET, "", me.0, me.1, None).await;
    let signed_out = call(&app, Method::GET, "", me.0, None, None).await;
    let all = call(&app, Method::POST, "/read-all", me.0, me.1, None).await;

    let data = &list.json()["data"];
    assert_eq!(list.header("cache-control"), Some("no-store"));
    assert_eq!(data["unread"], 2);
    assert_eq!(data["items"][0]["id"], json!(second), "newest first");
    let item = &data["items"][1];
    assert_eq!(item["title"], "ঈদ অফার");
    assert_eq!(item["body"], "Half price today.", "not translated");
    assert_eq!(item["type"], "deeplink");
    assert_eq!(item["target"], "notice_details");
    assert_eq!(item["params"], json!({"id": "42"}));
    assert_eq!(item["url"], Value::Null);
    assert_eq!(item["readAt"], Value::Null);
    let image = item["imageUrl"].as_str().unwrap();
    assert!(image.starts_with("http") && image.ends_with(IMAGE));
    assert_eq!(badge.json()["data"], json!({"unread": 2}));
    assert_eq!(read.json()["data"], json!({"unread": 1}), "{}", read.body);
    assert!(after.json()["data"]["items"][1]["readAt"].is_string());
    let items = signed_out.json()["data"]["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1, "not Ada's own message");
    assert_eq!(items[0]["id"], json!(first));
    assert_eq!(all.json()["data"], json!({"unread": 0}));
}

#[tokio::test]
async fn inbox_calls_need_an_install_or_a_valid_token() {
    let app = TestApp::new().await;
    let phone = Uuid::now_v7().to_string();

    let nobody = call(&app, Method::GET, "", None, None, None).await;
    let bad_id = call(&app, Method::GET, "/unread", Some("phone"), None, None).await;
    let expired = call(&app, Method::GET, "", Some(&phone), Some("old"), None).await;
    let bad_body = call(
        &app,
        Method::POST,
        "/read",
        Some(&phone),
        None,
        Some(json!({"pushIds": "x"})),
    )
    .await;
    let too_many = call(
        &app,
        Method::POST,
        "/read",
        Some(&phone),
        None,
        Some(json!({"pushIds": vec![Uuid::now_v7(); 51]})),
    )
    .await;
    let empty = call(&app, Method::GET, "", Some(&phone), None, None).await;

    assert_eq!(nobody.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(bad_id.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(expired.status, StatusCode::UNAUTHORIZED);
    assert_eq!(bad_body.status, StatusCode::BAD_REQUEST);
    assert_eq!(too_many.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(empty.json()["data"], json!({"items": [], "unread": 0}));
}
