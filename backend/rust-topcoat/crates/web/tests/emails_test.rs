//! `/admin/emails` (roadmap 3.4): the texts of the emails the server sends,
//! and the emails themselves once a text was changed.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode, header};
use serde_json::json;
use topcoat::router::Body;

const CODE: &str = "/admin/emails/app.sign_in_code";
const WELCOME: &str = "/admin/emails/app.welcome";

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

#[tokio::test]
async fn an_edited_text_is_previewed_tested_sent_and_reset() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let text = form(&[
        ("revision", "0"),
        ("subject[en]", "Code {{code}}"),
        ("body[en]", "Type {{code}} in <b>{{app_name}}</b>."),
        ("subject[bn]", "কোড {{code}}"),
        ("body[bn]", "{{code}} লিখুন।"),
    ]);

    let list = app.get("/admin/emails", Some(&cookie)).await;
    let page = app.get(CODE, Some(&cookie)).await;
    let post = |action: &'static str, body: String| {
        let (app, cookie) = (&app, &cookie);
        async move {
            app.post_form(&format!("{CODE}/{action}"), &body, Some(cookie), true)
                .await
        }
    };
    let preview = post("preview", text.clone()).await;
    let tested = post("test", text.clone()).await;
    let tests = app.fakes.mailer.sent();
    let refused = post(
        "save",
        form(&[("revision", "0"), ("subject[en]", "Hi"), ("body[en]", "Hi")]),
    )
    .await;
    let saved = post("save", text).await;
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/code")
        .header(header::ACCEPT_LANGUAGE, "bn-BD")
        .body(Body::from(json!({"email": "ada@example.com"}).to_string()))
        .unwrap();
    app.send(request).await;
    let sent = app.fakes.mailer.sent().pop().unwrap();
    let edited = app.get(CODE, Some(&cookie)).await;
    let reset = post("reset", String::new()).await;
    let after = app.get(CODE, Some(&cookie)).await;

    assert!(list.body.contains("To app users") && list.body.contains("Password reset"));
    assert!(page.body.contains("{{minutes}}") && page.body.contains("Must be in the text"));
    assert!(preview.body.contains("Code 123456"));
    assert!(
        preview.body.contains("&lt;b&gt;KMP.BD&lt;"),
        "text, not HTML"
    );
    assert!(tested.body.contains("Sent 2 tests to owner@example.com"));
    assert_eq!(tests.len(), 2);
    assert!(tests.iter().all(|email| email.to == "owner@example.com"));
    assert!(refused.body.contains("Keep {{code}} in the text"));
    assert_eq!(saved.header("hx-redirect"), Some(CODE));
    assert!(sent.subject.starts_with("কোড "), "{}", sent.subject);
    assert_eq!(sent.to, "ada@example.com");
    assert!(edited.body.contains("Your text") && edited.body.contains("Use the built-in text"));
    assert_eq!(reset.header("hx-redirect"), Some(CODE));
    assert!(!after.body.contains("Use the built-in text"));
}

#[tokio::test]
async fn the_welcome_email_is_sent_once_it_is_turned_on() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let register = |email: &'static str| {
        let app = &app;
        async move {
            app.api(
                Method::POST,
                "/api/v1/auth/register",
                Some(&json!({"email": email, "password": "app password 1", "name": "Buy now"})),
                None,
            )
            .await
        }
    };

    register("first@example.com").await;
    let before = app.fakes.mailer.sent().len();
    let saved = app
        .post_form(
            &format!("{WELCOME}/save"),
            &form(&[
                ("revision", "0"),
                ("subject[en]", "Welcome to {{app_name}}"),
                ("body[en]", "Glad you are here."),
                ("enabled", "true"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    let registered = register("second@example.com").await;
    let sent = app.fakes.mailer.sent();

    assert_eq!(before, 0, "off until an admin turns it on");
    assert_eq!(saved.header("hx-redirect"), Some(WELCOME));
    assert_eq!(registered.status, StatusCode::CREATED);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "second@example.com");
    assert_eq!(sent[0].subject, "Welcome to KMP.BD");
}

#[tokio::test]
async fn viewers_read_only_and_unknown_emails_are_not_found() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;
    let text = form(&[("subject[en]", "{{code}}"), ("body[en]", "{{code}}")]);

    let page = app.get(CODE, Some(&cookie)).await;
    let unknown = app.get("/admin/emails/app.nope", Some(&cookie)).await;
    let mut refused = Vec::new();
    for action in ["save", "test", "reset"] {
        let path = format!("{CODE}/{action}");
        refused.push(app.post_form(&path, &text, Some(&cookie), true).await);
    }

    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Send me a test"));
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert!(refused.iter().all(|r| r.status == StatusCode::FORBIDDEN));
    assert_eq!(app.fakes.mailer.sent(), []);
}
