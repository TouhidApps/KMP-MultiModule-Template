//! Login analytics (roadmap 5.6): what the sign-in routes record, and the
//! admin page.

mod common;

use app_core::clock::Clock;
use app_domain::{
    auth::{AdminRepository, TwoFactor, TwoFactorRepository, totp},
    shared::Email,
};
use common::{ADMIN_EMAIL, PASSWORD, TestApp, VIEWER_EMAIL};
use http::{Method, StatusCode};
use serde_json::json;

/// Every recorded try as `who method outcome email`, oldest first.
fn tries(app: &TestApp) -> Vec<String> {
    app.fakes
        .login_analytics
        .all()
        .iter()
        .map(|row| {
            format!(
                "{} {} {} {}",
                row.audience.as_str(),
                row.method.as_str(),
                row.outcome.as_str(),
                row.email_hint.as_deref().unwrap_or("-")
            )
        })
        .collect()
}

async fn api(app: &TestApp, path: &str, body: serde_json::Value) -> common::TestResponse {
    let uri = format!("/api/v1/auth/{path}");
    app.api(Method::POST, &uri, Some(&body), None).await
}

#[tokio::test]
async fn every_way_into_the_app_is_recorded() {
    let app = TestApp::new().await;
    let ada = json!({"email": "ada@example.com", "password": "app password 1"});
    api(&app, "register", ada.clone()).await;
    api(&app, "register", ada.clone()).await;
    api(&app, "sign-in", ada.clone()).await;
    let wrong = json!({"email": "ada@example.com", "password": "nope"});
    api(&app, "sign-in", wrong).await;
    api(
        &app,
        "sign-in",
        json!({"email": "hunter2", "password": "x"}),
    )
    .await;
    api(&app, "code", json!({"email": "bob@example.com"})).await;
    let wrong = json!({"email": "bob@example.com", "code": "000000"});
    api(&app, "verify-code", wrong).await;
    let code = app.fakes.mailer.last_code().unwrap();
    let right = json!({"email": "bob@example.com", "code": code});
    let tokens = api(&app, "verify-code", right).await;
    assert_eq!(tokens.status, StatusCode::OK);
    api(&app, "google", json!({"idToken": "forged"})).await;
    // Staying signed in is not a sign-in, and a broken body is no try.
    let refresh = tokens.json()["data"]["refreshToken"].clone();
    api(&app, "refresh", json!({"refreshToken": refresh})).await;
    api(&app, "sign-in", json!({})).await;

    assert_eq!(
        tries(&app),
        [
            "app register account_created a***@example.com",
            "app register not_accepted a***@example.com",
            "app password signed_in a***@example.com",
            "app password wrong_details a***@example.com",
            "app password wrong_details -",
            "app email_code code_sent b***@example.com",
            "app email_code wrong_details b***@example.com",
            "app email_code account_created b***@example.com",
            "app google wrong_details -",
        ]
    );
}

#[tokio::test]
async fn deleting_an_account_deletes_its_tries() {
    let app = TestApp::new().await;
    let ada = json!({"email": "ada@example.com", "password": "app password 1"});
    let tokens = api(&app, "register", ada).await.json();
    let token = tokens["data"]["accessToken"].as_str().unwrap().to_owned();
    let delete = |password: &str| json!({"password": password});
    let uri = "/api/v1/me/delete";

    let wrong = delete("nope");
    app.api(Method::POST, uri, Some(&wrong), Some(&token)).await;
    assert_eq!(tries(&app).len(), 1);

    let right = delete("app password 1");
    let gone = app.api(Method::POST, uri, Some(&right), Some(&token)).await;
    assert_eq!(gone.status, StatusCode::OK);
    assert_eq!(tries(&app), Vec::<String>::new());
}

const SECRET: [u8; 20] = [7; 20];

async fn turn_on_two_step(app: &TestApp) {
    let email = Email::parse(ADMIN_EMAIL).unwrap();
    let admin = app.fakes.admins.find_by_email(&email).await.unwrap();
    let admin_id = admin.unwrap().id;
    let now = app.fakes.clock.now();
    let two_factor = TwoFactor {
        admin_id,
        secret: SECRET.to_vec(),
        enabled_at: None,
        last_used_step: None,
        created_at: now,
    };
    let repository = &app.fakes.two_factor;
    repository.save_pending(&two_factor).await.unwrap();
    assert!(repository.enable(admin_id, now, 0).await.unwrap());
}

#[tokio::test]
async fn admin_sign_ins_are_recorded_with_each_step() {
    let app = TestApp::new().await;
    app.sign_in().await;
    let owner = ADMIN_EMAIL.replace('@', "%40");
    let login = |password: &str| format!("email={owner}&password={}", password.replace(' ', "+"));
    app.post_form("/auth/login", &login("nope"), None, true)
        .await;

    // A code by email, then the second step.
    let owner_form = format!("email={owner}");
    app.post_form("/auth/email-code/send", &owner_form, None, true)
        .await;
    let code = app.fakes.mailer.last_code().unwrap();
    let verify = |code: &str| format!("email={owner}&code={code}");
    let uri = "/auth/email-code/verify";
    app.post_form(uri, &verify("000000"), None, true).await;
    app.post_form(uri, &verify(&code), None, true).await;

    turn_on_two_step(&app).await;
    let step = app
        .post_form("/auth/login", &login(PASSWORD), None, false)
        .await;
    let cookie = step.cookie_named("second_step").unwrap();
    let uri = "/auth/two-factor";
    app.post_form(uri, "code=000000", Some(&cookie), true).await;
    let code = totp::code_at_step(&SECRET, totp::step_at(app.fakes.clock.now()));
    let done = app
        .post_form(uri, &format!("code={code}"), Some(&cookie), false)
        .await;
    assert!(done.session_cookie().is_some());

    let hint = format!(
        "{}***@{}",
        &ADMIN_EMAIL[..1],
        ADMIN_EMAIL.split_once('@').unwrap().1
    );
    let expected = [
        "password signed_in",
        "password wrong_details",
        "email_code code_sent",
        "email_code wrong_details",
        "email_code signed_in",
        "password needs_two_step",
        "two_step wrong_details",
        "two_step signed_in",
    ]
    .map(|step| format!("admin {step} {hint}"));
    assert_eq!(tries(&app), expected);
}

#[tokio::test]
async fn viewers_see_the_numbers_and_find_tries() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;
    let page = "/admin/login-analytics";
    let empty = app.get(page, Some(&cookie)).await;
    assert!(empty.body.contains("No tries here."));

    let ada = json!({"email": "ada@example.com", "password": "app password 1"});
    api(&app, "register", ada).await;
    api(&app, "code", json!({"email": "bob@example.com"})).await;
    let wrong = json!({"email": "ada@example.com", "password": "nope"});
    api(&app, "sign-in", wrong).await;

    let shown = app.get(page, Some(&cookie)).await.body;
    for text in [
        "50%",
        "last 30 days: 50% got one",
        "Wrong details",
        "a***@example.com",
        "/admin/users/",
    ] {
        assert!(shown.contains(text), "{text}");
    }
    assert!(!shown.contains("ada@example.com"));
    let admins = format!("{page}?who=admin&days=7");
    let admins = app.get(&admins, Some(&cookie)).await.body;
    assert!(admins.contains("v***@example.com") && !admins.contains("New accounts"));

    for (query, ada, bob) in [
        ("who=app&q=&result=", true, true),
        ("result=failed", true, false),
        ("q=bob%40example.com", false, true),
        ("q=198.51.100.1", false, false),
    ] {
        let uri = format!("{page}/rows?{query}");
        let found = app.htmx_get(&uri, Some(&cookie)).await.body;
        assert!(!found.contains("<html"));
        assert_eq!(found.contains("a***@"), ada, "{query}");
        assert_eq!(found.contains("b***@"), bob, "{query}");
    }
    for query in ["who=x", "days=8", "result=x"] {
        let bad = app.get(&format!("{page}?{query}"), Some(&cookie)).await;
        assert!(bad.status.is_client_error(), "{query}");
    }
}

#[tokio::test]
async fn others_see_nothing() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("faq@example.com", &["faqs.view"])
        .await;
    let other = app.sign_in_as("faq@example.com").await;
    for uri in ["/admin/login-analytics", "/admin/login-analytics/rows"] {
        let hidden = app.get(uri, Some(&other)).await;
        assert_eq!(hidden.status, StatusCode::FORBIDDEN);
    }
}
