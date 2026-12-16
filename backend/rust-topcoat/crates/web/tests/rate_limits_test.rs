//! Rate limits of the API (roadmap 5.7), and the admin page.

mod common;

use common::{TestApp, TestResponse, VIEWER_EMAIL};
use http::{Method, Request, StatusCode};
use serde_json::json;
use topcoat::router::{Body, RemoteAddr};

const INSTALL: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f";

/// A call from `address`, with more headers.
async fn call(app: &TestApp, address: &str, uri: &str, headers: &[(&str, &str)]) -> TestResponse {
    let mut request = Request::builder().uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut request = request.body(Body::empty()).unwrap();
    let remote = format!("{address}:4000").parse().unwrap();
    request.extensions_mut().insert(RemoteAddr(remote));
    app.send(request).await
}

/// Lowers all limits to 30 a minute for an address, 10 for the others.
async fn low_limits(app: &TestApp, cookie: &str) {
    let form = "_module=rate_limits&rate_limits.blocking=true&rate_limits.per_address=30\
                &rate_limits.per_install=10&rate_limits.per_user=10&rate_limits.keep_days=30";
    let saved = app
        .post_form("/admin/settings/save", form, Some(cookie), true)
        .await;
    assert!(saved.body.contains("Settings saved."), "{}", saved.body);
}

#[tokio::test]
async fn an_install_over_the_limit_gets_429_with_the_time_to_wait() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    low_limits(&app, &cookie).await;
    let install = [("X-Installation-Id", INSTALL)];
    for _ in 0..10 {
        let ok = call(&app, "203.0.113.7", "/api/v1/faqs", &install).await;
        assert_eq!(ok.status, StatusCode::OK);
    }

    let refused = call(&app, "203.0.113.7", "/api/v1/faqs", &install).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.json()["error"]["code"], "too_many_requests");
    assert_eq!(refused.json()["data"], json!(null));
    let wait: u64 = refused.header("retry-after").unwrap().parse().unwrap();
    assert!((1..=120).contains(&wait));
    assert!(refused.header("x-request-id").is_some());

    let other = call(&app, "203.0.113.7", "/api/v1/faqs", &[]).await;
    assert_eq!(other.status, StatusCode::OK, "the address is below its own");
    app.fakes.clock.advance(chrono::Duration::seconds(120));
    let later = call(&app, "203.0.113.7", "/api/v1/faqs", &install).await;
    assert_eq!(later.status, StatusCode::OK);
}

#[tokio::test]
async fn only_the_api_is_limited_and_made_up_installs_do_not_help() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    low_limits(&app, &cookie).await;
    let mut statuses = Vec::new();
    for number in 0..31_u128 {
        let id = uuid::Uuid::from_u128(number).to_string();
        let headers = [("X-Installation-Id", id.as_str())];
        let answer = call(&app, "203.0.113.7", "/api/v1/faqs", &headers).await;
        statuses.push(answer.status);
    }
    assert!(
        statuses[..30]
            .iter()
            .all(|status| *status == StatusCode::OK)
    );
    assert_eq!(statuses[30], StatusCode::TOO_MANY_REQUESTS);

    for uri in ["/", "/health", "/auth/login"] {
        let page = call(&app, "203.0.113.7", uri, &[]).await;
        assert_eq!(page.status, StatusCode::OK, "{uri}");
    }
    let neighbour = call(&app, "203.0.113.8", "/api/v1/faqs", &[]).await;
    assert_eq!(neighbour.status, StatusCode::OK);
}

#[tokio::test]
async fn a_user_is_limited_on_all_addresses_and_forgotten_with_the_account() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    low_limits(&app, &cookie).await;
    let ada = json!({"email": "ada@example.com", "password": "app password 1"});
    let tokens = app
        .api(Method::POST, "/api/v1/auth/register", Some(&ada), None)
        .await
        .json();
    let token = tokens["data"]["accessToken"].as_str().unwrap().to_owned();
    let bearer = format!("Bearer {token}");
    for last in 1..=10 {
        let address = format!("203.0.113.{last}");
        let headers = [("Authorization", bearer.as_str())];
        let me = call(&app, &address, "/api/v1/me", &headers).await;
        assert_eq!(me.status, StatusCode::OK, "{}", me.body);
    }
    let headers = [("Authorization", bearer.as_str())];
    let refused = call(&app, "203.0.113.99", "/api/v1/me", &headers).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    let forged = [("Authorization", "Bearer nope")];
    let unknown = call(&app, "203.0.113.99", "/api/v1/me", &forged).await;
    assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);

    app.rate_limits.save_counted().await.unwrap();
    let page = app
        .get("/admin/rate-limits?kind=user", Some(&cookie))
        .await
        .body;
    assert!(page.contains("href=\"/admin/users/") && page.contains("GET /api/v1/me"));

    app.fakes.clock.advance(chrono::Duration::seconds(120));
    let body = json!({"password": "app password 1"});
    let deleted = app
        .api(Method::POST, "/api/v1/me/delete", Some(&body), Some(&token))
        .await;
    assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.body);
    app.rate_limits.save_counted().await.unwrap();
    let page = app.get("/admin/rate-limits?kind=user", Some(&cookie)).await;
    assert!(page.body.contains("No call was refused."));
}

#[tokio::test]
async fn admins_see_callers_and_refused_calls() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let empty = app.get("/admin/rate-limits", Some(&cookie)).await;
    assert!(empty.body.contains("No busy callers in these days."));

    low_limits(&app, &cookie).await;
    for _ in 0..33 {
        call(&app, "203.0.113.7", "/api/v1/pages/about", &[]).await;
    }
    for _ in 0..70 {
        call(&app, "172.18.0.1", "/api/v1/faqs", &[]).await;
    }
    app.rate_limits.save_counted().await.unwrap();

    let page = app
        .get("/admin/rate-limits?days=7", Some(&cookie))
        .await
        .body;
    for text in [
        "30 per IP address, 10 per install, 10 per user",
        "203.0.113.7",
        "GET /api/v1/pages/{slug}",
        "set TRUSTED_PROXIES",
        "Change in Settings",
    ] {
        assert!(page.contains(text), "{text}");
    }
    assert!(!page.contains("pages/about"), "patterns, not addresses");
    let rows = app
        .htmx_get("/admin/rate-limits/rows?kind=address", Some(&cookie))
        .await;
    assert!(rows.body.contains("3×") && !rows.body.contains("<html"));
    let wrong = app.get("/admin/rate-limits?kind=x", Some(&cookie)).await;
    assert!(wrong.status.is_client_error());
}

#[tokio::test]
async fn the_page_needs_its_permission_and_says_when_refusing_is_off() {
    let app = TestApp::new().await;
    let owner = app.sign_in().await;
    let saved = app
        .post_form(
            "/admin/settings/save",
            "_module=rate_limits",
            Some(&owner),
            true,
        )
        .await;
    assert!(saved.body.contains("Settings saved."), "{}", saved.body);
    let page = app.get("/admin/rate-limits", Some(&owner)).await;
    assert!(page.body.contains("Refusing is off"));

    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let page = app.get("/admin/rate-limits", Some(&viewer)).await;
    assert_eq!(page.status, StatusCode::OK);
    app.add_admin_with_permissions("users@example.com", &["users.view"])
        .await;
    let other = app.sign_in_as("users@example.com").await;
    for uri in ["/admin/rate-limits", "/admin/rate-limits/rows"] {
        let refused = app.get(uri, Some(&other)).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{uri}");
    }
}
