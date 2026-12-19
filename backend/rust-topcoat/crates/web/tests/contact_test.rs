//! The website's contact form (roadmap 4.2).

mod common;

use app_domain::feedback::{FeedbackCategory, FeedbackSource};
use common::{TestApp, TestResponse};
use http::StatusCode;

const GOOD: &str =
    "lang=en&category=question&email=Lin%40example.com&message=How+do+I+start%3F&website=";

async fn post(app: &TestApp, uri: &str, form: &str) -> TestResponse {
    app.post_form(uri, form, None, false).await
}

#[tokio::test]
async fn a_message_arrives_as_feedback_and_a_reload_cannot_resend_it() {
    let app = TestApp::prod().await;

    let form = app.get("/contact", None).await;
    let sent = post(&app, "/contact", GOOD).await;
    let thanks = app.get("/contact?sent=1", None).await;

    assert_eq!(form.status, StatusCode::OK, "{}", form.body);
    assert_eq!(form.body.matches("<h1").count(), 1);
    assert!(
        !form.body.contains("noindex"),
        "search engines may index it"
    );
    assert!(
        !form.body.contains("<script src"),
        "the form needs no JavaScript"
    );
    assert!(
        form.body
            .contains("<form method=\"post\" action=\"/contact\"")
    );
    assert_eq!(sent.status, StatusCode::SEE_OTHER);
    assert_eq!(sent.header("location"), Some("/contact?sent=1"));
    assert!(thanks.body.contains("Thank you!"));
    assert!(
        !thanks.body.contains(r#"action="/contact""#),
        "no contact form to send again"
    );
    let all = app.fakes.feedback.all();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].source, FeedbackSource::Website);
    assert_eq!(all[0].category, FeedbackCategory::Question);
    assert_eq!(all[0].message, "How do I start?");
    assert_eq!(all[0].answer_to(), Some("lin@example.com"));
    assert!(!all[0].from_account);
}

#[tokio::test]
async fn the_trap_field_drops_the_message_but_says_thanks() {
    let app = TestApp::new().await;

    let bot = post(&app, "/contact", &format!("{GOOD}http%3A%2F%2Fspam.test")).await;

    assert_eq!(bot.header("location"), Some("/contact?sent=1"));
    assert_eq!(app.fakes.feedback.all(), []);
}

#[tokio::test]
async fn mistakes_show_the_form_again_as_typed_in_its_language() {
    let app = TestApp::new().await;

    let english = post(&app, "/contact", "lang=en&category=&email=&message=%3Cb%3E").await;
    let bangla = post(
        &app,
        "/contact?view=app",
        "lang=bn&category=bug&email=nope&message=It+crashes",
    )
    .await;

    assert_eq!(english.status, StatusCode::UNPROCESSABLE_ENTITY);
    for text in [
        "Choose a topic.",
        "Enter a valid email address.",
        "Write between 5 and 5000 characters.",
        ">&lt;b&gt;</textarea>",
    ] {
        assert!(english.body.contains(text), "{text}: {}", english.body);
    }
    assert_eq!(bangla.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bangla.body.contains("<html lang=\"bn\""));
    assert!(bangla.body.contains("সঠিক ইমেইল ঠিকানা দিন।"));
    assert!(bangla.body.contains("value=\"nope\"") && bangla.body.contains("It crashes"));
    assert!(bangla.body.contains("action=\"/contact?view=app\""));
    assert!(
        !bangla.body.contains("<header"),
        "still without the site frame"
    );
    assert_eq!(app.fakes.feedback.all(), []);
}

#[tokio::test]
async fn one_email_is_limited() {
    let app = TestApp::new().await;
    for _ in 0..5 {
        post(&app, "/contact", GOOD).await;
    }

    let sixth = post(&app, "/contact", GOOD).await;

    assert_eq!(sixth.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(sixth.body.contains("try again in an hour"));
    assert!(sixth.body.contains("How do I start?"), "the text is kept");
    assert_eq!(app.fakes.feedback.all().len(), 5);
}

#[tokio::test]
async fn the_form_is_in_every_language_and_linked() {
    let app = TestApp::new().await;

    let bangla = app.get("/bn/contact", None).await;
    let sent = post(&app, "/contact", &GOOD.replace("lang=en", "lang=bn")).await;
    let home = app.get("/", None).await;
    let sitemap = app.get("/sitemap.xml", None).await;

    assert!(bangla.body.contains("যোগাযোগ করুন"));
    assert!(bangla.body.contains("name=\"lang\" value=\"bn\""));
    assert!(bangla.body.contains("hreflang=\"en\""));
    assert_eq!(sent.header("location"), Some("/bn/contact?sent=1"));
    // The menu, the footer and the call to action at the end of the page.
    assert_eq!(home.body.matches("href=\"/contact\"").count(), 3);
    assert!(sitemap.body.contains("localhost:3000/contact</loc>"));
    assert!(sitemap.body.contains("/bn/contact</loc>"));
}

#[tokio::test]
async fn admins_can_turn_it_off() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let saved = app
        .post_form(
            "/admin/settings/save",
            "_module=feedback",
            Some(&cookie),
            true,
        )
        .await;
    assert!(saved.body.contains("Settings saved."), "{}", saved.body);

    for path in ["/contact", "/bn/contact"] {
        assert_eq!(app.get(path, None).await.status, StatusCode::NOT_FOUND);
    }
    let refused = post(&app, "/contact", GOOD).await;
    let home = app.get("/", None).await;
    let sitemap = app.get("/sitemap.xml", None).await;

    assert_eq!(refused.status, StatusCode::NOT_FOUND);
    assert!(!home.body.contains("/contact"));
    assert!(!sitemap.body.contains("/contact"));
    assert_eq!(app.fakes.feedback.all(), []);
}
