//! The sum on the sign-in, registration and other public forms.

mod common;

use app_domain::feedback::FeedbackSource;
use common::{ADMIN_EMAIL, PASSWORD, TestApp};
use http::StatusCode;

const REGISTER: &str = "name=Ada&email=ada%40example.com&password=correct+horse+battery+staple&password_confirmation=correct+horse+battery+staple";
const CONTACT: &str = "lang=bn&category=question&email=lin%40example.com&message=How+do+I+start";

fn login() -> String {
    format!(
        "email={}&password={}",
        ADMIN_EMAIL.replace('@', "%40"),
        PASSWORD.replace(' ', "+")
    )
}

/// The token in a page; there must be exactly one.
fn token(body: &str) -> &str {
    let parts: Vec<&str> = body.split("name=\"captcha_token\" value=\"").collect();
    assert_eq!(parts.len(), 2, "one sum per form");
    parts[1].split('"').next().unwrap()
}

#[tokio::test]
async fn the_forms_show_a_picture_but_not_the_sum() {
    let app = TestApp::new().await;
    for path in [
        "/auth/login",
        "/auth/register",
        "/auth/forgot-password",
        "/auth/email-code",
        "/contact",
        "/bn/contact",
    ] {
        let body = app.get(path, None).await.body;
        assert!(body.contains("src=\"data:image/png;base64,"), "{path}");
        token(&body);
        assert!(!body.contains("=?"), "{path}");
        assert_eq!(body.contains("/auth/captcha"), path.starts_with("/auth"));
    }

    let another = app.htmx_get("/auth/captcha", None).await;
    assert_eq!(another.header("cache-control"), Some("no-store"));
    assert!(another.body.contains("data:image/png") && !another.body.contains("<html"));
}

#[tokio::test]
async fn the_sum_on_the_page_signs_in_once() {
    let app = TestApp::new().await;
    let page = app.get("/auth/login", None).await.body;
    let token = token(&page);
    let answer = app.fakes.captcha_service().solve(token);
    let form = format!("{}&captcha_token={token}&captcha={answer}", login());

    let first = app.post_form("/auth/login", &form, None, false).await;
    assert!(first.session_cookie().is_some());

    let again = app.post_form("/auth/login", &form, None, false).await;
    assert!(again.session_cookie().is_none());
    let location = again.header("location").unwrap();
    assert_eq!(location, "/auth/login?failed=captcha");
    let page = app.get(location, None).await.body;
    assert!(page.contains("That was not the answer") && !page.contains("incorrect"));
}

#[tokio::test]
async fn nothing_happens_without_the_right_answer() {
    let app = TestApp::new().await;
    for (uri, form) in [
        ("/auth/login", login()),
        ("/auth/register", REGISTER.to_owned()),
        ("/auth/forgot-password", login()),
        ("/auth/email-code/send", login()),
        ("/contact", CONTACT.to_owned()),
    ] {
        let challenge = app.fakes.captcha_service().new_sum();
        for sum in [
            "captcha=".to_owned(),
            format!("captcha_token={}&captcha=99", challenge.token),
        ] {
            let answer = app
                .post_form(uri, &format!("{form}&{sum}"), None, true)
                .await;
            assert!(answer.session_cookie().is_none());
            assert!(
                answer.body.contains("aria-invalid=\"true\""),
                "{uri} {}",
                answer.body
            );
            // A new one to try again with.
            assert_ne!(token(&answer.body), challenge.token);
            assert!(!answer.body.contains(PASSWORD));
        }
    }
    assert_eq!(app.fakes.mailer.sent(), []);
    assert_eq!(app.fakes.feedback.all(), []);
    let recorded = app.fakes.login_analytics.all();
    assert_eq!(recorded.len(), 4, "two sign-ins, two codes");
    assert!(
        recorded
            .iter()
            .all(|row| row.outcome.as_str() == "wrong_captcha")
    );
}

#[tokio::test]
async fn the_contact_form_keeps_the_text_and_speaks_bangla() {
    let app = TestApp::new().await;
    let wrong = app
        .post_form("/contact", &format!("{CONTACT}&captcha=1"), None, false)
        .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(wrong.body.contains("How do I start") && wrong.body.contains("উত্তর ঠিক হয়নি"));

    let sent = app.post_form("/contact", CONTACT, None, false).await;
    assert_eq!(sent.status, StatusCode::SEE_OTHER);
    let all = app.fakes.feedback.all();
    assert_eq!(all[0].source, FeedbackSource::Website);
}

#[tokio::test]
async fn a_new_code_by_email_starts_with_a_new_sum() {
    let app = TestApp::new().await;
    let email = ADMIN_EMAIL.replace('@', "%40");
    let form = format!("email={email}&code=");
    let step = app
        .post_form("/auth/email-code/again", &form, None, true)
        .await;

    token(&step.body);
    assert!(step.body.contains(&format!("value=\"{ADMIN_EMAIL}\"")));
    assert_eq!(app.fakes.mailer.sent(), []);
}
