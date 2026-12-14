mod common;

use app_core::clock::Clock;
use app_domain::auth::{AdminRepository, totp};
use common::{ADMIN_EMAIL, PASSWORD, TestApp};
use http::StatusCode;

fn form_value(value: &str) -> String {
    value.replace('@', "%40").replace(' ', "+")
}

fn decode_base32(text: &str) -> Vec<u8> {
    let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut buffer, mut bits, mut out) = (0_u32, 0_u32, Vec::new());
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        buffer = (buffer << 5) | u32::try_from(alphabet.find(c).unwrap()).unwrap();
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buffer >> bits) & 0xff).unwrap());
        }
    }
    out
}

/// Turns two-step sign-in on for the owner; returns the secret and recovery codes.
async fn turn_on(app: &TestApp) -> (Vec<u8>, Vec<String>) {
    let admin = app
        .fakes
        .admins
        .find_by_email(&app_domain::shared::Email::parse(ADMIN_EMAIL).unwrap())
        .await
        .unwrap()
        .unwrap();
    let service = app.fakes.two_factor_service();
    let setup = service.begin_setup(&admin).await.unwrap();
    let secret = decode_base32(&setup.secret);
    let codes = service
        .confirm_setup(&admin, &code_now(app, &secret))
        .await
        .unwrap();
    // The set-up code is used; the next one comes a step later.
    app.fakes
        .clock
        .advance(chrono::Duration::seconds(totp::STEP_SECONDS));
    (secret, codes)
}

fn code_now(app: &TestApp, secret: &[u8]) -> String {
    totp::code_at_step(secret, totp::step_at(app.fakes.clock.now()))
}

async fn password_step(app: &TestApp) -> common::TestResponse {
    app.post_form(
        "/auth/login",
        &format!(
            "email={}&password={}",
            form_value(ADMIN_EMAIL),
            form_value(PASSWORD)
        ),
        None,
        false,
    )
    .await
}

#[tokio::test]
async fn admins_set_up_two_step_sign_in_on_their_profile() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let profile = app.get("/admin/profile", Some(&cookie)).await;
    let started = app
        .post_form("/admin/profile/two-factor-start", "", Some(&cookie), true)
        .await;
    let key = started
        .body
        .split(r#"font-mono text-sm break-all">"#)
        .nth(1)
        .and_then(|rest| rest.split('<').next())
        .expect("the key is shown");
    let secret = decode_base32(key);
    let wrong = app
        .post_form(
            "/admin/profile/two-factor-confirm",
            "code=000000",
            Some(&cookie),
            true,
        )
        .await;
    let confirmed = app
        .post_form(
            "/admin/profile/two-factor-confirm",
            &format!("code={}", code_now(&app, &secret)),
            Some(&cookie),
            true,
        )
        .await;
    let after = app.get("/admin/profile", Some(&cookie)).await;

    assert!(profile.body.contains("Set up two-step sign-in"));
    assert!(
        started.body.contains(r#"src="data:image/svg+xml;base64,"#),
        "QR code"
    );
    assert!(wrong.body.contains("That code is not right."));
    assert!(
        wrong.body.contains("data:image/svg+xml"),
        "the QR code stays"
    );
    assert!(confirmed.body.contains("Save these recovery codes now."));
    assert_eq!(
        confirmed.body.matches("<li>").count(),
        10,
        "ten recovery codes"
    );
    assert!(after.body.contains("10 recovery codes left."));
}

#[tokio::test]
async fn sign_in_asks_for_the_code_before_starting_a_session() {
    let app = TestApp::new().await;
    let (secret, _) = turn_on(&app).await;

    let password = password_step(&app).await;
    let step = password
        .cookie_named("second_step")
        .expect("second-step cookie");
    let page = app.get("/auth/two-factor", Some(&step)).await;
    let wrong = app
        .post_form("/auth/two-factor", "code=000000", Some(&step), true)
        .await;
    let right = app
        .post_form(
            "/auth/two-factor",
            &format!("code={}", code_now(&app, &secret)),
            Some(&step),
            true,
        )
        .await;

    assert_eq!(password.status, StatusCode::SEE_OTHER);
    assert_eq!(password.header("location"), Some("/auth/two-factor"));
    assert!(
        password.session_cookie().is_none(),
        "no session before the code"
    );
    assert!(step.contains("__Host-"), "a hardened cookie: {step}");
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Enter your code"));
    assert!(wrong.body.contains("That code is not right."));
    assert_eq!(right.header("hx-redirect"), Some("/admin"));
    let session = right.session_cookie().expect("a session after the code");
    assert_eq!(
        app.get("/admin", Some(&session)).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_recovery_code_also_works() {
    let app = TestApp::new().await;
    let (_, codes) = turn_on(&app).await;

    let step = password_step(&app)
        .await
        .cookie_named("second_step")
        .unwrap();
    let signed_in = app
        .post_form(
            "/auth/two-factor",
            &format!("code={}", codes[0]),
            Some(&step),
            true,
        )
        .await;

    assert_eq!(signed_in.header("hx-redirect"), Some("/admin"));
}

#[tokio::test]
async fn the_code_page_needs_a_live_second_step() {
    let app = TestApp::new().await;
    turn_on(&app).await;

    let without = app.get("/auth/two-factor", None).await;
    let forged = app
        .get("/auth/two-factor", Some("__Host-second_step=forged"))
        .await;
    let login = app.get("/auth/login?failed=expired", None).await;

    assert_eq!(without.status, StatusCode::SEE_OTHER);
    assert_eq!(
        without.header("location"),
        Some("/auth/login?failed=expired")
    );
    assert_eq!(forged.status, StatusCode::SEE_OTHER);
    assert!(login.body.contains("Two-step sign-in timed out"));
}

#[tokio::test]
async fn too_many_wrong_codes_send_the_admin_back_to_the_password() {
    let app = TestApp::new().await;
    turn_on(&app).await;
    let step = password_step(&app)
        .await
        .cookie_named("second_step")
        .unwrap();

    let mut last = None;
    for _ in 0..5 {
        last = Some(
            app.post_form("/auth/two-factor", "code=000000", Some(&step), true)
                .await,
        );
    }

    assert_eq!(
        last.unwrap().header("hx-redirect"),
        Some("/auth/login?failed=expired")
    );
}

#[tokio::test]
async fn admins_without_two_step_sign_in_go_straight_in() {
    let app = TestApp::new().await;

    let response = password_step(&app).await;

    assert_eq!(response.header("location"), Some("/admin"));
    assert!(response.session_cookie().is_some());
    assert!(response.cookie_named("second_step").is_none());
}

#[tokio::test]
async fn email_code_sign_in_also_asks_for_the_code() {
    let app = TestApp::new().await;
    turn_on(&app).await;
    app.post_form(
        "/auth/email-code/send",
        &format!("email={}", form_value(ADMIN_EMAIL)),
        None,
        true,
    )
    .await;
    let emailed = app.fakes.mailer.last_code().expect("code emailed");

    let verified = app
        .post_form(
            "/auth/email-code/verify",
            &format!("email={}&code={emailed}", form_value(ADMIN_EMAIL)),
            None,
            true,
        )
        .await;

    assert_eq!(verified.header("hx-redirect"), Some("/auth/two-factor"));
    assert!(verified.session_cookie().is_none());
    assert!(verified.cookie_named("second_step").is_some());
}
