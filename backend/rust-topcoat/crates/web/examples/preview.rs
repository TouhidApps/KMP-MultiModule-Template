//! Runs the admin panel on in-memory data: no PostgreSQL needed.
//! Handy for UI work. Data is lost on restart. Emails (sign-in codes, reset
//! links) are printed to the terminal.
//!
//! ```sh
//! cargo run -p app-web --example preview
//! # open http://127.0.0.1:3000 and sign in with owner@example.com / preview-password
//! ```

use std::sync::Arc;

use app_core::{
    clock::Clock,
    config::{AppEnv, Secret, SeedAdmin},
};
use app_domain::{
    access::BuiltinRole,
    auth::{AdminRepository, AdminStatus},
    captcha::{Captcha, Challenge, SumCaptcha},
    jobs::{Enqueue, JobRepository, builtin},
    registry::job_catalog,
    testing::InMemory,
};
use app_infrastructure::{mail::LogMailer, telemetry};
use app_web::{
    AppState, router,
    state::{Features, HealthCheck},
};
use async_trait::async_trait;

struct AlwaysHealthy;

#[async_trait]
impl HealthCheck for AlwaysHealthy {
    async fn is_healthy(&self) -> bool {
        true
    }
}

#[tokio::main]
async fn main() {
    // Dropped: the preview shows made-up server errors, not its own.
    drop(telemetry::init(AppEnv::Uat));
    let mut fakes = InMemory::new();
    fakes.site.app_name = "KMP.BD".into();
    let mut demo_users = Vec::new();
    for index in 1..=80 {
        let name = format!("Demo User {index}");
        demo_users.push(fakes.add_user(
            &format!("user{index}@example.com"),
            (index % 3 != 0).then_some(name.as_str()),
        ));
    }
    seed_devices(&fakes, &demo_users).await;
    seed_sign_ins(&fakes, &demo_users).await;
    seed_pages(&fakes).await;
    seed_legal(&fakes).await;
    seed_faqs(&fakes).await;
    seed_notices(&fakes).await;
    seed_banners(&fakes).await;

    let mut deps = fakes.auth_deps();
    deps.emails = Arc::new(fakes.email_service_with(Arc::new(LogMailer)));
    let settings = Arc::new(fakes.settings_service());
    let features = Features {
        users: Arc::new(fakes.users_service()),
        app_status: Arc::new(fakes.app_status_service()),
        settings: settings.clone(),
        app_analytics: Arc::new(fakes.app_analytics_service(settings.clone())),
        web_analytics: Arc::new(fakes.web_analytics_service(settings.clone())),
        login_analytics: Arc::new(fakes.login_analytics_service(settings.clone())),
        app_errors: Arc::new(fakes.app_errors_service(settings.clone())),
        server_errors: Arc::new(fakes.server_errors_service(settings.clone())),
        outgoing_calls: Arc::new(fakes.outgoing_calls_service(settings.clone())),
        rate_limits: Arc::new(fakes.rate_limits_service(settings.clone())),
        backups: Arc::new(fakes.backups_service(settings)),
        system_health: Arc::new(fakes.system_health_service()),
        features: fakes.shared_feature_service(),
        pages: Arc::new(fakes.pages_service()),
        legal: Arc::new(fakes.legal_service()),
        captcha: preview_captcha(&fakes),
        faqs: Arc::new(fakes.faqs_service()),
        landing: Arc::new(fakes.landing_service()),
        notices: Arc::new(fakes.notices_service()),
        banners: Arc::new(fakes.banners_service()),
        media: Arc::new(fakes.media_service()),
        push: Arc::new(fakes.push_service()),
        push_templates: Arc::new(fakes.push_template_service()),
        feedback: Arc::new(fakes.feedback_service()),
        files: Arc::new(fakes.files_service()),
        jobs: Arc::new(fakes.jobs_service()),
        two_factor: fakes.two_factor.clone(),
        accounts: Arc::new(fakes.account_service()),
        devices: Arc::new(fakes.devices_service()),
        health: Arc::new(AlwaysHealthy),
    };
    let state = AppState::new(AppEnv::Uat, deps, features).expect("state");
    state
        .auth
        .ensure_seed_admin(&SeedAdmin {
            email: "owner@example.com".into(),
            password: Secret::new("preview-password"),
        })
        .await
        .expect("seed admin");
    // Added after the seed, which only runs while no admin exists. A pending
    // registration, like one from /auth/register: a viewer waiting for approval.
    let pending = fakes
        .add_admin_with_role("pending@example.com", BuiltinRole::Viewer)
        .await;
    fakes
        .admins
        .set_status(pending.id, AdminStatus::Pending)
        .await
        .expect("in-memory");

    seed_jobs(&fakes).await;
    seed_media(&fakes).await;
    seed_pushes(&fakes).await;
    seed_push_templates(&fakes).await;
    seed_feedback(&fakes, &demo_users).await;
    seed_app_analytics(&fakes).await;
    seed_web_analytics(&fakes).await;
    tokio::spawn(app_web::jobs::save_web_counts(state.web_analytics.clone()));
    seed_login_analytics(&fakes).await;
    seed_app_errors(&fakes).await;
    seed_server_errors(&fakes).await;
    seed_outgoing_calls(&fakes).await;
    seed_backups(&fakes).await;
    seed_rate_limits(&fakes, &demo_users).await;
    tokio::spawn(app_web::jobs::save_api_calls(state.rate_limits.clone()));

    println!("Preview on http://127.0.0.1:3000 (owner@example.com / preview-password)");
    let landing = state.landing_cache.clone();
    let locales = state.site.locales.clone();
    let site = router(state);
    tokio::spawn(app_web::landing_cache::keep_fresh(
        landing,
        site.clone(),
        locales,
    ));
    topcoat::start(site).await.expect("server");
}

/// 90 days of visits, with fewer on weekends and a campaign last week.
async fn seed_web_analytics(fakes: &InMemory) {
    use app_domain::web_analytics::{WebAnalyticsRepository, WebCounts, WebKind};

    let today = fakes.clock.now().date_naive();
    let mut counts = WebCounts::default();
    for days_ago in 0..90_u64 {
        let day = today - chrono::Days::new(days_ago);
        let visits = (200 - days_ago) / if days_ago % 7 < 2 { 2 } else { 1 };
        let campaign = if days_ago < 7 { 60 } else { 0 };
        for (kind, name, count) in [
            (WebKind::View, "/", visits + campaign),
            (WebKind::View, "/faq", visits / 3),
            (WebKind::View, "/about", visits / 5),
            (WebKind::View, "/contact", visits / 9),
            (WebKind::Visit, "/", visits + campaign),
            (WebKind::Visit, "/faq", visits / 8),
            (WebKind::Source, "(direct)", visits / 2),
            (WebKind::Source, "google.com", visits / 2 + visits / 8),
            (WebKind::Source, "newsletter", campaign),
            (WebKind::Campaign, "newsletter / email / new-year", campaign),
            (WebKind::StoreClick, "android", visits / 6),
            (WebKind::StoreClick, "ios", visits / 10),
        ] {
            if count > 0 {
                counts.0.insert((day, kind, name.to_owned()), count);
            }
        }
    }
    fakes
        .web_analytics
        .save(&counts, u32::MAX)
        .await
        .expect("in-memory");
}

/// Who, method, outcomes, email name (empty: a new person) and device.
const DEMO_SIGN_INS: [(&str, &str, &str, &str, &str); 12] = [
    ("app", "password", "signed_in", "ada", "Android 15"),
    (
        "app",
        "email_code",
        "code_sent account_created",
        "",
        "iPhone",
    ),
    ("app", "email_code", "code_sent", "", "Android 15"),
    ("app", "google", "signed_in", "grace", "Android 14"),
    (
        "app",
        "password",
        "wrong_details signed_in",
        "linus",
        "iPhone",
    ),
    ("app", "password", "signed_in", "ada", "Android 15"),
    (
        "app",
        "register",
        "not_accepted account_created",
        "",
        "Android 16",
    ),
    ("app", "email_code", "code_sent wrong_details", "", "iPhone"),
    ("app", "apple", "signed_in", "alan", "iPhone"),
    ("admin", "password", "needs_two_step", "owner", "Mac OS X"),
    (
        "admin",
        "two_step",
        "wrong_details signed_in",
        "owner",
        "Mac OS X",
    ),
    (
        "admin",
        "password",
        "wrong_details too_many_tries",
        "root",
        "script",
    ),
];

/// 30 days of sign-ins and sign-ups, and a script guessing a password.
async fn seed_login_analytics(fakes: &InMemory) {
    use app_domain::{
        login_analytics::{Attempt, Device, LoginAnalyticsRepository, email_fingerprint},
        shared::Email,
    };

    for hours_ago in 1..720_i64 {
        let row = usize::try_from(hours_ago % 12).expect("small");
        let (audience, method, outcomes, name, device) = DEMO_SIGN_INS[row];
        let name = match name {
            "" => format!("p{hours_ago}"),
            known => known.to_owned(),
        };
        let email = Email::parse(&format!("{name}@example.com")).expect("an email");
        let ip = match audience {
            "admin" => format!("203.0.113.{}", device.len()),
            _ => format!("198.51.100.{}", hours_ago % 60),
        };
        for (step, outcome) in (0..).zip(outcomes.split(' ')) {
            let minutes_ago = hours_ago * 60 - step;
            let attempt = Attempt {
                id: uuid::Uuid::now_v7(),
                at: fakes.clock.now() - chrono::Duration::minutes(minutes_ago),
                audience: audience.parse().expect("a name"),
                method: method.parse().expect("a name"),
                outcome: outcome.parse().expect("a name"),
                email_hash: Some(email_fingerprint(&email)),
                email_hint: Some(format!("{}***@example.com", &name[..1])),
                user_id: None,
                ip: Some(ip.clone()),
                user_agent: Some(format!("KMP/1.2.0 ({device})")),
                device: Device::of(device),
            };
            let saved = fakes.login_analytics.insert(&attempt, Some(&email)).await;
            saved.expect("in-memory");
        }
    }
}

/// A growing app: 90 days, more phones each week, most on the new version.
async fn seed_app_analytics(fakes: &InMemory) {
    use app_domain::app_analytics::{AppAnalyticsRepository, EventBatch, EventInput};
    use app_domain::app_status::Platform;

    let event = |name: &str, screen: &str, element: &str| EventInput {
        name: name.into(),
        screen: Some(screen.into()),
        element: Some(element.into()),
    };
    let installs: Vec<_> = (0..160).map(|_| uuid::Uuid::now_v7()).collect();
    let today = fakes.clock.now().date_naive();
    for days_ago in (0..90_usize).rev() {
        let day = today - chrono::Days::new(days_ago as u64);
        let known = installs.len() - days_ago;
        for (number, install) in installs.iter().take(known).enumerate() {
            // Not everyone opens the app every day.
            if (number * 7 + days_ago * 3) % 5 > 2 {
                continue;
            }
            let platform = match number % 10 {
                0..=5 => Platform::Android,
                6..=8 => Platform::Ios,
                _ => Platform::Web,
            };
            let version = match (number % 4, days_ago) {
                (0, 0..=20) | (1 | 2, 0..=12) => "1.2.0",
                (3, _) => "1.0.3",
                _ => "1.1.0",
            };
            let mut events = vec![event("screen_view", "home", "")];
            events.extend(
                ["profile", "settings", "notification", "about", "language"]
                    .into_iter()
                    .take(number % 6)
                    .map(|screen| event("screen_view", screen, "")),
            );
            events.push(event("ui_click", "home", "tab_profile"));
            if number % 3 == 0 {
                events.push(event("ui_click", "profile", "save_button"));
                events.push(event("profile_saved", "", ""));
            }
            if number % 11 == 0 {
                events.push(event("profile_save_failed", "", ""));
            }
            let batch = EventBatch::new(platform, version, Some(*install), &events);
            fakes
                .app_analytics
                .record(&batch, day, 10_000)
                .await
                .expect("in-memory");
        }
    }
}

/// Three errors over the last two weeks: a crash, a bad response that two
/// platforms share, and a small one.
async fn seed_app_errors(fakes: &InMemory) {
    use app_domain::app_errors::{AppErrorRepository, ErrorInput};

    const CRASH: &str = "kotlin.IllegalStateException: No user in state\n\
        \tat bd.kmp.profile.ProfileViewModel.save(ProfileViewModel.kt:64)\n\
        \tat bd.kmp.profile.ProfileViewModel.onEvent(ProfileViewModel.kt:31)\n\
        \tat bd.kmp.profile.ProfileScreenKt.ProfileScreen(ProfileScreen.kt:88)";
    let error = |platform: &str, version: &str, class: &str, tag: &str, message: &str| ErrorInput {
        platform: platform.into(),
        app_version: version.into(),
        build: Some(12),
        os_version: Some(if platform == "ios" { "19.1" } else { "16" }.into()),
        model: Some(
            if platform == "ios" {
                "iPhone 17"
            } else {
                "Pixel 9"
            }
            .into(),
        ),
        tag: Some(tag.into()),
        message: message.into(),
        exception_class: Some(class.into()),
        screen: Some("profile".into()),
        ..ErrorInput::default()
    };
    let now = fakes.clock.now();
    for days_ago in (0..14_u32).rev() {
        let at = now - chrono::Duration::days(days_ago.into());
        let mut reports = Vec::new();
        for _ in 0..(3 + days_ago * 7 % 11) {
            reports.push(error(
                if days_ago % 2 == 0 { "ios" } else { "android" },
                if days_ago > 6 { "1.1.0" } else { "1.2.0" },
                "kotlinx.serialization.SerializationException",
                "profile.data",
                "load failed for ada@example.com: expected 'name' at offset 120",
            ));
        }
        if days_ago < 4 {
            for _ in 0..(9 - days_ago * 2) {
                reports.push(ErrorInput {
                    fatal: true,
                    stack_trace: Some(CRASH.into()),
                    ..error(
                        "android",
                        "1.2.0",
                        "kotlin.IllegalStateException",
                        "crash",
                        "No user in state",
                    )
                });
            }
        }
        if days_ago == 9 {
            reports.push(error(
                "desktop",
                "1.1.0",
                "java.io.IOException",
                "preferences",
                "Can't write /Users/ada/.kmp/settings.json",
            ));
        }
        for report in reports.into_iter().filter_map(|report| report.clean(at)) {
            fakes
                .app_errors
                .record(&report, at, 100)
                .await
                .expect("in-memory");
        }
    }
}

/// Two weeks of backups, one of them failed.
async fn seed_backups(fakes: &InMemory) {
    use app_domain::{
        backups::{Backup, BackupRepository, BackupState},
        system_health::BackupHealth,
    };
    use chrono::Duration;

    let now = fakes.clock.now();
    for days in 0..14_i64 {
        let mut backup = Backup::start(now - Duration::days(days) - Duration::hours(6));
        let finished_at = backup.started_at + Duration::seconds(48 + days * 3);
        backup.state = if days == 5 {
            BackupState::Failed {
                finished_at,
                reason: "pg_dump: error: connection to server failed: timeout expired".into(),
            }
        } else {
            BackupState::Done {
                finished_at,
                size_bytes: 12_400_000 - days.unsigned_abs() * 90_000,
            }
        };
        fakes.backups.insert(&backup).await.expect("in-memory");
    }
    fakes.system.set_backups(BackupHealth {
        last_at: Some(now - Duration::hours(6)),
        is_scheduled: true,
    });
}

/// With `PREVIEW_CAPTCHA=off` any answer is right, so that scripts and browser
/// tools can sign in to the preview. The server has no such switch.
struct AnyAnswer(SumCaptcha);

#[async_trait::async_trait]
impl Captcha for AnyAnswer {
    fn new_challenge(&self) -> Challenge {
        self.0.new_challenge()
    }

    async fn check(&self, _token: &str, _answer: &str) -> app_core::error::AppResult<bool> {
        Ok(true)
    }
}

fn preview_captcha(fakes: &InMemory) -> Arc<dyn Captcha> {
    let sum = fakes.captcha_service();
    if std::env::var("PREVIEW_CAPTCHA").is_ok_and(|value| value == "off") {
        return Arc::new(AnyAnswer(sum));
    }
    Arc::new(sum)
}

/// A month of calls, with one address and one install that went too far.
async fn seed_rate_limits(fakes: &InMemory, users: &[app_domain::users::AppUser]) {
    use app_domain::{
        rate_limits::{BlockedTimes, CallCounts, CallTally, Caller, RateLimitRepository},
        shared::hour_of,
    };
    use chrono::Duration;
    use uuid::Uuid;

    let now = fakes.clock.now();
    let mut counts = CallCounts::default();
    let tally = |calls, blocked| CallTally { calls, blocked };
    for day in 0..30_u32 {
        let hour = hour_of(now - Duration::days(day.into()));
        let calls = 4_000 + u64::from(day * 7_919 % 1_700);
        let refused = if day == 2 {
            1_840
        } else {
            u64::from(day % 5) * 3
        };
        counts.traffic.insert(hour, tally(calls + refused, refused));
        for last in 2..9_u8 {
            let caller = Caller::address([198, 51, 100, last].into());
            counts.add_caller(hour, &caller, tally(900 / u64::from(last), 0));
        }
        for (user, share) in users.iter().zip(1..) {
            counts.add_caller(hour, &Caller::user(user.id), tally(240 / share, 0));
        }
    }
    let scraper = Caller::address([203, 0, 113, 7].into());
    let install = Caller::install(Uuid::from_u128(0x8f0e_6f9c_2f53_4c8e_9d7a_5a1b_2c3d_4e5f));
    let proxy = Caller::address([172, 18, 0, 1].into());
    counts.add_caller(hour_of(now), &proxy, tally(2_100, 0));
    for (caller, route, times, days) in [
        (&scraper, "GET /api/v1/pages/{slug}", 1_520, 2),
        (&scraper, "GET /api/v1/faqs", 320, 2),
        (&install, "POST /api/v1/app-events", 12, 1),
    ] {
        let last_at = now - Duration::days(days);
        counts.add_caller(hour_of(last_at), caller, tally(times * 2, times));
        counts.add_blocked(
            hour_of(last_at),
            caller,
            route,
            BlockedTimes { times, last_at },
        );
    }
    fakes.rate_limits.save(&counts).await.expect("in-memory");
}

/// A busy day with two refused emails and a push outage.
async fn seed_outgoing_calls(fakes: &InMemory) {
    use app_domain::outgoing_calls::{FinishedCall, Operation};

    let now = fakes.clock.now();
    let call = |operation, minutes_ago: u32, duration_ms: u64, failed: Option<(u16, &str)>| {
        let (place, request) = match operation {
            Operation::PushSignIn | Operation::PushSend => ("push.send", false),
            Operation::FileRead => ("GET /files/{key}", true),
            Operation::FileWrite => ("POST /admin/media/upload", true),
            Operation::GoogleKeys | Operation::AppleKeys => ("POST /api/v1/auth/social", true),
            _ => ("POST /auth/email-code", true),
        };
        fakes.calls.record(FinishedCall {
            operation,
            started_at: now - chrono::Duration::minutes(i64::from(minutes_ago)),
            duration_ms,
            status: match (failed, operation.provider()) {
                (Some((0, _)), _) | (_, app_domain::outgoing_calls::Provider::Storage) => None,
                (Some((status, _)), _) => Some(status),
                (None, app_domain::outgoing_calls::Provider::Email) => Some(250),
                _ => Some(200),
            },
            error: failed.map(|(_, error)| error.to_owned()),
            place: Some(place.into()),
            request_id: request.then(uuid::Uuid::now_v7),
        });
    };
    for number in 0..1_250_u32 {
        call(Operation::PushSend, 180, u64::from(90 + number % 140), None);
    }
    for number in 0..35_u32 {
        call(
            Operation::EmailSend,
            number * 30,
            u64::from(210 + number * 17),
            None,
        );
        call(
            Operation::FileRead,
            number * 20,
            u64::from(12 + number),
            None,
        );
    }
    call(Operation::PushSignIn, 181, 320, None);
    call(Operation::GoogleKeys, 60, 145, None);
    call(Operation::AppleKeys, 200, 410, None);
    call(Operation::FileWrite, 95, 88, None);
    call(
        Operation::EmailSend,
        12,
        1_430,
        Some((550, "permanent error (550): mailbox unavailable")),
    );
    call(
        Operation::EmailSend,
        44,
        10_002,
        Some((0, "Connection error: connection timed out")),
    );
    call(
        Operation::PushSend,
        179,
        15_000,
        Some((503, "FCM answered 503; sending resumes later")),
    );
    fakes
        .outgoing_calls_service(Arc::new(fakes.settings_service()))
        .save_recorded()
        .await
        .expect("in-memory");
}

/// A failing page, a failing job and a panic.
async fn seed_server_errors(fakes: &InMemory) {
    use app_domain::server_errors::{CapturedError, ServerErrorRepository, ServerErrorSource};

    let now = fakes.clock.now();
    let page = CapturedError {
        source: ServerErrorSource::Request,
        place: Some("GET /admin/users/{user_id}".into()),
        event: "request failed".into(),
        error: Some("pool timed out while waiting for an open connection".into()),
        file: "crates/web/src/http/error.rs".into(),
        line: Some(22),
        ..CapturedError::default()
    };
    let job = CapturedError {
        source: ServerErrorSource::Job,
        place: Some("push.send".into()),
        event: "job failed".into(),
        error: Some("FCM answered 401: the service account was refused".into()),
        file: "crates/web/src/jobs.rs".into(),
        line: Some(195),
        context: "worker=0\nattempt=5\njob=0190a0a0-0000-7000-8000-000000000009".into(),
        ..CapturedError::default()
    };
    let panic = CapturedError {
        source: ServerErrorSource::Request,
        place: Some("POST /api/v1/feedback".into()),
        event: "panicked".into(),
        error: Some("index out of bounds: the len is 3 but the index is 3".into()),
        file: "crates/domain/src/feedback/service.rs".into(),
        line: Some(88),
        panic: true,
        backtrace: Some(
            "   0: app_domain::feedback::service::FeedbackService::submit\n             \
             at ./crates/domain/src/feedback/service.rs:88:21\n   \
             1: app_web::app::api::v1::feedback::submit\n             \
             at ./crates/web/src/app/api/v1/feedback.rs:74:10"
                .into(),
        ),
        ..CapturedError::default()
    };
    for (error, times) in [
        (job, [0, 0, 0, 0, 1, 2]),
        (panic, [0, 0, 0, 0, 0, 1]),
        (page, [2, 0, 5, 1, 0, 14]),
    ] {
        for (days_ago, times) in (0..6_i64).rev().zip(times) {
            for minute in 0..times {
                let at = now
                    - chrono::Duration::days(days_ago)
                    - chrono::Duration::minutes(i64::from(times - minute));
                let report = CapturedError {
                    occurred_at: at,
                    request_id: (error.source == ServerErrorSource::Request)
                        .then(uuid::Uuid::now_v7),
                    ..error.clone()
                }
                .clean();
                fakes
                    .server_errors
                    .record(&[report], 100)
                    .await
                    .expect("in-memory");
            }
        }
    }
}

/// Four messages: one with a screenshot and a note, one resolved.
async fn seed_feedback(fakes: &InMemory, users: &[app_domain::users::AppUser]) {
    use app_domain::{
        app_status::Platform,
        feedback::{
            FeedbackDevice, FeedbackInput, FeedbackSource, FeedbackStatus, Screenshot, Sender,
        },
        shared::Email,
    };

    let owner = fakes
        .admins
        .find_by_email(&Email::parse("owner@example.com").expect("email"))
        .await
        .expect("in-memory")
        .expect("the seeded owner")
        .actor();
    let service = fakes.feedback_service();
    let phone = FeedbackDevice {
        platform: Some(Platform::Android),
        app_version: Some("1.2.0".into()),
        build: Some(12),
        os_version: Some("15".into()),
        model: Some("Pixel 9".into()),
        locale: Some("bn-BD".into()),
    };
    let messages = [
        ("praise", "Lovely app, thank you!", ""),
        (
            "feature",
            "Please add a dark theme for the home screen.",
            "lin@example.com",
        ),
        ("question", "ভাষা কীভাবে বদলাব?", ""),
        (
            "bug",
            "The list stays empty after I turn the phone.\n\n1. Open Home\n2. Turn the phone\n3. Scroll down",
            "",
        ),
    ];
    for (index, (category, message, email)) in messages.into_iter().enumerate() {
        let is_bug = category == "bug";
        let sent = service
            .send(
                if email.is_empty() {
                    FeedbackSource::App
                } else {
                    FeedbackSource::Website
                },
                &Sender {
                    user_id: is_bug.then(|| users[0].id),
                    ..Sender::default()
                },
                FeedbackInput {
                    category: category.into(),
                    message: message.into(),
                    email: email.into(),
                    device: if email.is_empty() {
                        phone.clone()
                    } else {
                        FeedbackDevice::default()
                    },
                },
                is_bug.then(|| Screenshot {
                    original_name: "home.png".into(),
                    bytes: gradient_png(270, 600, [79, 70, 229], [226, 232, 240]),
                }),
            )
            .await
            .expect("valid");
        if index == 0 {
            service
                .set_status(&owner, sent.id, FeedbackStatus::Resolved)
                .await
                .expect("in-memory");
        }
        if is_bug {
            service
                .add_note(&owner, sent.id, "Same report from a tablet last week.")
                .await
                .expect("in-memory");
        }
        fakes.clock.advance(chrono::Duration::minutes(7));
    }
}

/// Three push templates, one already used twice.
async fn seed_push_templates(fakes: &InMemory) {
    use app_core::locale::Localized;
    use app_domain::{push::TemplateInput, shared::Email};

    let owner = fakes
        .admins
        .find_by_email(&Email::parse("owner@example.com").expect("email"))
        .await
        .expect("in-memory")
        .expect("the seeded owner")
        .actor();
    let service = fakes.push_template_service();
    let message = |name: &str, title: (&str, &str), body: (&str, &str)| TemplateInput {
        name: name.into(),
        title: Localized::new().with("en", title.0).with("bn", title.1),
        body: Localized::new().with("en", body.0).with("bn", body.1),
        action: "default".into(),
        ..TemplateInput::default()
    };
    let update = TemplateInput {
        action: "app_update".into(),
        ..message(
            "App update",
            ("A new version is out", "নতুন সংস্করণ এসেছে"),
            (
                "Update for the latest fixes.",
                "সর্বশেষ সংশোধনের জন্য আপডেট করুন।",
            ),
        )
    };
    let maintenance = TemplateInput {
        action: "deeplink".into(),
        screen: "notices".into(),
        ..message(
            "Planned maintenance",
            ("Planned maintenance tonight", "আজ রাতে রক্ষণাবেক্ষণ"),
            ("The app pauses 1–2 AM.", "রাত ১টা–২টা অ্যাপ বন্ধ থাকবে।"),
        )
    };
    let weekly = message(
        "Weekly tips",
        ("This week's tip", "এই সপ্তাহের টিপস"),
        ("Open the app to read it.", "পড়তে অ্যাপ খুলুন।"),
    );
    for input in [update, maintenance, weekly] {
        let template = service.create(&owner, input).await.expect("valid");
        if template.name == "App update" {
            service.mark_used(template.id).await.expect("in-memory");
            service.mark_used(template.id).await.expect("in-memory");
        }
    }
}

/// A message in English and Bangla that opens the notification list.
fn demo_push(title: (&str, &str), body: (&str, &str)) -> app_domain::push::PushInput {
    use app_core::locale::Localized;

    app_domain::push::PushInput {
        title: Localized::new().with("en", title.0).with("bn", title.1),
        body: Localized::new().with("en", body.0).with("bn", body.1),
        action: "default".into(),
        ..app_domain::push::PushInput::default()
    }
}

/// A push scheduled for next week and a draft.
async fn seed_planned_pushes(
    service: &app_domain::push::PushService,
    owner: &app_domain::shared::Actor,
) {
    use app_domain::push::PushInput;
    use chrono::Duration;

    // Next week, Bangla phones only.
    let scheduled = service
        .create(
            owner,
            PushInput {
                action: "web_url".into(),
                url: "https://example.com/blog/pohela-boishakh".into(),
                locales: vec!["bn".into()],
                scheduled_at: Some(service.now() + Duration::days(7)),
                ..demo_push(
                    ("Pohela Boishakh greetings", "শুভ নববর্ষ"),
                    ("Read our new-year note.", "আমাদের নববর্ষের শুভেচ্ছা পড়ুন।"),
                )
            },
        )
        .await
        .expect("in-memory");
    service
        .send(owner, scheduled.id, scheduled.revision)
        .await
        .expect("in-memory");

    // A draft, waiting for a test send.
    service
        .create(
            owner,
            demo_push(
                ("New: dark mode", "নতুন: ডার্ক মোড"),
                (
                    "Turn it on in Settings → Appearance.",
                    "সেটিংস → অ্যাপিয়ারেন্স থেকে চালু করুন।",
                ),
            ),
        )
        .await
        .expect("in-memory");
}

/// Received on every Android phone, opened on a third of all phones.
async fn record_demo_opens(
    service: &app_domain::push::PushService,
    push_id: uuid::Uuid,
    installs: &[(uuid::Uuid, app_domain::app_status::Platform)],
) {
    use app_domain::{
        app_status::Platform,
        push::{PushEvent, PushEventKind},
    };

    for (index, (installation, platform)) in installs.iter().enumerate() {
        let mut events = Vec::new();
        if *platform == Platform::Android {
            events.push(PushEventKind::Received);
        }
        if index % 3 == 0 {
            events.push(PushEventKind::Opened);
        }
        let events: Vec<PushEvent> = events
            .into_iter()
            .map(|kind| PushEvent {
                push_id,
                kind,
                at: service.now(),
            })
            .collect();
        service
            .record_events(*installation, &events)
            .await
            .expect("in-memory");
    }
}

/// One push in each state, with opens from some devices. The preview has
/// no Firebase credentials, like a UAT server without them: pushes are
/// "sent" to the log and the page says so.
async fn seed_pushes(fakes: &InMemory) {
    use app_domain::{
        app_status::Platform,
        push::{PushInput, SenderMode},
        shared::Email,
    };
    use chrono::Duration;
    use uuid::Uuid;

    fakes.push_sender.set_mode(SenderMode::LogOnly);
    let service = fakes.push_service();
    let owner = fakes
        .admins
        .find_by_email(&Email::parse("owner@example.com").expect("email"))
        .await
        .expect("in-memory")
        .expect("the seeded owner")
        .actor();
    let installs: Vec<(Uuid, Platform)> = fakes
        .devices
        .all()
        .into_iter()
        .filter(|device| device.push_token.is_some())
        .map(|device| (device.installation_id, device.platform))
        .collect();

    // Sent to everyone, opened from a third of the phones.
    let offer = service
        .create(
            &owner,
            PushInput {
                action: "deeplink".into(),
                screen: "notice_details".into(),
                param: "42".into(),
                ..demo_push(
                    ("Eid offer: half price on Pro", "ঈদ অফার: প্রো অর্ধেক দামে"),
                    (
                        "Today only. Tap to see what's included.",
                        "শুধু আজ। কী কী আছে দেখতে ট্যাপ করুন।",
                    ),
                )
            },
        )
        .await
        .expect("in-memory");
    service
        .send(&owner, offer.id, offer.revision)
        .await
        .expect("in-memory");
    service.run_send(offer.id).await.expect("in-memory");
    record_demo_opens(&service, offer.id, &installs).await;
    fakes.clock.advance(Duration::hours(3));

    // Android users on an old version, stopped half-way by an admin.
    let update = service
        .create(
            &owner,
            PushInput {
                action: "app_update".into(),
                platforms: vec![Platform::Android],
                ..demo_push(
                    ("Update for faster sign-in", "দ্রুত সাইন-ইনের জন্য আপডেট করুন"),
                    (
                        "Version 1.2 is ready in Google Play.",
                        "গুগল প্লেতে ১.২ সংস্করণ এসেছে।",
                    ),
                )
            },
        )
        .await
        .expect("in-memory");
    service
        .send(&owner, update.id, update.revision)
        .await
        .expect("in-memory");
    service.stop(&owner, update.id).await.expect("in-memory");
    fakes.clock.advance(Duration::hours(1));

    seed_planned_pushes(&service, &owner).await;
}

/// Planned schedules and one job in each state, for `/admin/jobs`. The
/// preview runs no workers: its clock stands still.
async fn seed_jobs(fakes: &InMemory) {
    fakes
        .scheduler(Arc::new(job_catalog()))
        .tick()
        .await
        .expect("in-memory");
    let jobs = fakes.jobs_service();
    let queue = |kind: &'static str, delay: Option<chrono::Duration>| {
        let jobs = &jobs;
        async move {
            jobs.enqueue(
                kind,
                serde_json::Value::Null,
                Enqueue {
                    delay,
                    unique_key: None,
                },
            )
            .await
            .expect("in-memory")
            .expect("queued")
        }
    };
    queue(builtin::CLEANUP.kind, None).await;
    let runner = fakes.job_runner(app_web::jobs::handlers(app_web::jobs::HandlerDeps {
        jobs: fakes.jobs.clone(),
        sessions: fakes.sessions.clone(),
        tokens: fakes.tokens.clone(),
        app_tokens: fakes.app_tokens.clone(),
        app_codes: fakes.app_codes.clone(),
        sign_ins: fakes.sign_ins.clone(),
        push: Arc::new(fakes.push_service()),
        feedback: Arc::new(fakes.feedback_service()),
        app_analytics: Arc::new(fakes.app_analytics_service(Arc::new(fakes.settings_service()))),
        web_analytics: Arc::new(fakes.web_analytics_service(Arc::new(fakes.settings_service()))),
        login_analytics: Arc::new(
            fakes.login_analytics_service(Arc::new(fakes.settings_service())),
        ),
        app_errors: Arc::new(fakes.app_errors_service(Arc::new(fakes.settings_service()))),
        server_errors: Arc::new(fakes.server_errors_service(Arc::new(fakes.settings_service()))),
        outgoing_calls: Arc::new(fakes.outgoing_calls_service(Arc::new(fakes.settings_service()))),
        rate_limits: Arc::new(fakes.rate_limits_service(Arc::new(fakes.settings_service()))),
        backups: Arc::new(fakes.backups_service(Arc::new(fakes.settings_service()))),
        clock: fakes.clock(),
    }));
    runner.run_once(10).await.expect("in-memory");
    let failed = queue(builtin::SESSIONS_CLEANUP.kind, None).await;
    fakes
        .jobs
        .fail(
            failed,
            fakes.clock.now(),
            "Demo: the database did not answer in time.",
            None,
        )
        .await
        .expect("in-memory");
    queue(
        builtin::SESSIONS_CLEANUP.kind,
        Some(chrono::Duration::hours(1)),
    )
    .await;
}

/// Demo installs: a mix of platforms, versions, languages and push states.
async fn seed_devices(fakes: &InMemory, users: &[app_domain::users::AppUser]) {
    use app_domain::{app_status::Platform, devices::DeviceCheckIn};

    let service = fakes.devices_service();
    let models = [
        (Platform::Android, "Pixel 9", "15"),
        (Platform::Ios, "iPhone 17", "26.1"),
        (Platform::Android, "Galaxy A55", "14"),
        (Platform::Ios, "iPad Air", "26.0"),
        (Platform::Android, "Redmi Note 14", "15"),
        (Platform::Desktop, "MacBook Pro", "macOS 26"),
    ];
    for index in 0..40_usize {
        let (platform, model, os) = models[index % models.len()];
        let user = (index % 4 != 3).then(|| users[index].id);
        service
            .check_in(
                DeviceCheckIn {
                    installation_id: uuid::Uuid::now_v7(),
                    platform,
                    app_version: if index % 5 == 0 { "1.1.0" } else { "1.2.0" }.into(),
                    build: if index % 5 == 0 { 11 } else { 12 },
                    os_version: Some(os.into()),
                    model: Some(model.into()),
                    locale: Some(if index % 2 == 0 { "bn-BD" } else { "en-US" }.into()),
                    push_token: (index % 3 != 0).then(|| format!("demo-fcm-token-{index}")),
                    // Two UAT builds, so test sends of pushes have phones.
                    test_build: matches!(index, 1 | 2),
                },
                user,
            )
            .await
            .expect("in-memory");
        fakes.clock.advance(chrono::Duration::minutes(7));
    }
}

/// Demo sign-in history for the first 30 users, so their pages have rows.
/// Addresses are from the documentation ranges (RFC 5737 / 3849).
async fn seed_sign_ins(fakes: &InMemory, users: &[app_domain::users::AppUser]) {
    use app_domain::users::account::{
        AccountRepository, IdentityProvider, SignInEvent, SignInHistoryRepository, SignInMethod,
    };

    let agents = [
        "KMP/1.2.0 (Android 15; Pixel 9)",
        "KMP/1.2.0 (iOS 26.1; iPhone 17)",
        "KMP/1.1.0 (Android 14; Galaxy A55)",
    ];
    // No passwords in the preview: demo accounts sign in with codes,
    // Google or Apple, and the providers they used are linked.
    let methods = [
        SignInMethod::EmailCode,
        SignInMethod::Google,
        SignInMethod::Apple,
    ];
    for (index, user) in users.iter().take(30).enumerate() {
        // Demo users all joined at the same moment, so the history spans the
        // few hours since then (the device seeding moved the clock on).
        let mut events = vec![(SignInMethod::EmailCode, user.created_at)];
        for step in 1..=(index % 5 + 1) {
            let minutes = i64::try_from(step * 40 + index).expect("small");
            events.push((
                methods[(index + step) % methods.len()],
                user.created_at + chrono::Duration::minutes(minutes),
            ));
        }
        for (step, (method, at)) in events.iter().enumerate() {
            let provider = match method {
                SignInMethod::Google => Some(IdentityProvider::Google),
                SignInMethod::Apple => Some(IdentityProvider::Apple),
                _ => None,
            };
            if let Some(provider) = provider {
                fakes
                    .accounts
                    .link_identity(user.id, provider, &format!("demo-{index}"), *at)
                    .await
                    .expect("in-memory");
            }
            fakes
                .sign_ins
                .record(&SignInEvent {
                    id: uuid::Uuid::now_v7(),
                    user_id: user.id,
                    method: *method,
                    ip: Some(format!("203.0.113.{}", (index * 7 + step) % 250 + 1)),
                    user_agent: Some(agents[(index + step) % agents.len()].into()),
                    at: *at,
                })
                .await
                .expect("in-memory");
        }
        let last = events.last().expect("at least one").1;
        fakes
            .accounts
            .record_sign_in(user.id, last)
            .await
            .expect("in-memory");
    }
}

/// The About page the migration seeds, plus a draft, as in a fresh database.
async fn seed_pages(fakes: &InMemory) {
    use app_core::locale::Localized;
    use app_domain::pages::{Page, PageRepository};

    let english = "We build an app that works the same on Android, iOS, desktop and the web.\n\n\
        ## What we care about\n\n\
        - **Speed:** it opens fast, even on a slow network.\n\
        - **Privacy:** we only keep what the app needs. See the [privacy policy](/privacy).\n\
        - **Your language:** use it in English or Bangla.\n\n\
        ## Contact\n\nQuestions or ideas? Write to us at [hello@example.com](mailto:hello@example.com).";
    let bangla = "আমরা এমন একটি অ্যাপ তৈরি করি যা অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ এবং ওয়েবে একইভাবে চলে।\n\n\
        ## যোগাযোগ\n\nপ্রশ্ন বা পরামর্শ? লিখুন [hello@example.com](mailto:hello@example.com) ঠিকানায়।";
    let now = fakes.clock.now();
    let page = |slug: &str, title: Localized, body: Localized, published: bool| Page {
        id: uuid::Uuid::now_v7(),
        slug: slug.into(),
        title,
        description: Localized::new().with("en", "Who makes the app, and how to reach us."),
        body,
        published,
        revision: 1,
        created_at: now,
        updated_at: now,
        updated_by: None,
    };
    for draft in [
        page(
            "about",
            Localized::new()
                .with("en", "About us")
                .with("bn", "আমাদের কথা"),
            Localized::new().with("en", english).with("bn", bangla),
            true,
        ),
        page(
            "help",
            Localized::new().with("en", "Help"),
            Localized::new().with("en", "## Getting started\n\nOpen the app and sign in."),
            false,
        ),
    ] {
        fakes.pages.insert(&draft).await.expect("in-memory");
    }
}

/// A published Privacy policy, and Terms with version 1 published and a
/// draft of version 2, so every state shows on `/admin/legal`.
async fn seed_legal(fakes: &InMemory) {
    use app_core::locale::Localized;
    use app_domain::legal::{LegalDocType, LegalRepository, LegalVersion};

    let now = fakes.clock.now();
    let version = |doc_type: LegalDocType, number: u32, body: &str, published: bool| LegalVersion {
        id: uuid::Uuid::now_v7(),
        doc_type,
        version: number,
        title: Localized::new().with("en", doc_type.label()),
        body: Localized::new().with("en", body),
        change_summary: Localized::new(),
        requires_acceptance: number == 1,
        effective_at: published.then(|| now - chrono::Duration::days(30)),
        published_at: published.then(|| now - chrono::Duration::days(30)),
        published_by: None,
        revision: 1,
        created_at: now,
        updated_at: now,
    };
    let privacy = "This policy explains what the preview app collects and why.\n\n\
        ## Information we collect\n\n- Your name and email address.\n- The app version and platform.\n\n\
        ## Contact\n\nWrite to [privacy@example.com](mailto:privacy@example.com).";
    let terms = "These terms apply when you use the preview app.\n\n## Your account\n\nKeep your sign-in details to yourself.";
    for row in [
        version(LegalDocType::Privacy, 1, privacy, true),
        version(LegalDocType::Terms, 1, terms, true),
        version(
            LegalDocType::Terms,
            2,
            &format!("{terms}\n\n## Content\n\nBe kind."),
            false,
        ),
    ] {
        fakes.legal.insert(&row).await.expect("in-memory");
    }
}

/// The starting FAQs of the migration, in English and Bangla, and one hidden.
async fn seed_faqs(fakes: &InMemory) {
    use app_core::locale::Localized;
    use app_domain::faqs::{Faq, FaqRepository};

    let now = fakes.clock.now();
    let rows = [
        (
            "Is the app free?",
            "Yes. Download it from your store and start using it right away.",
            "অ্যাপটি কি বিনামূল্যে?",
            "হ্যাঁ। আপনার স্টোর থেকে ডাউনলোড করুন এবং সঙ্গে সঙ্গে ব্যবহার শুরু করুন।",
            true,
        ),
        (
            "Which devices are supported?",
            "Android phones and tablets, iPhone and iPad, Windows, macOS and Linux desktops, and modern web browsers.",
            "কোন কোন ডিভাইসে চলে?",
            "অ্যান্ড্রয়েড ফোন ও ট্যাবলেট, আইফোন ও আইপ্যাড, উইন্ডোজ, ম্যাকওএস ও লিনাক্স ডেস্কটপ, এবং আধুনিক ওয়েব ব্রাউজার।",
            true,
        ),
        (
            "How do I get the latest version?",
            "Your store updates the app automatically. If an update is required, the app shows a button that takes you to the store.",
            "সর্বশেষ সংস্করণ কীভাবে পাব?",
            "আপনার স্টোর অ্যাপটি নিজে থেকেই আপডেট করে। আপডেট বাধ্যতামূলক হলে অ্যাপে একটি বোতাম দেখাবে, যা আপনাকে স্টোরে নিয়ে যাবে।",
            true,
        ),
        (
            "How is my data protected?",
            "Connections are encrypted and access is limited to what the app needs. Read the [privacy policy](/privacy) for the details.",
            "আমার তথ্য কীভাবে সুরক্ষিত থাকে?",
            "সব সংযোগ এনক্রিপ্ট করা থাকে এবং অ্যাপের যা প্রয়োজন শুধু সেটুকুতেই প্রবেশাধিকার থাকে। বিস্তারিত জানতে [গোপনীয়তা নীতি](/bn/privacy) পড়ুন।",
            true,
        ),
        (
            "Can I use the app offline?",
            "Most screens work offline and sync when you are back online.",
            "",
            "",
            false,
        ),
    ];
    for (position, (question, answer, question_bn, answer_bn, active)) in (1..).zip(rows) {
        let faq = Faq {
            id: uuid::Uuid::now_v7(),
            question: Localized::new()
                .with("en", question)
                .with("bn", question_bn),
            answer: Localized::new().with("en", answer).with("bn", answer_bn),
            active,
            position,
            revision: 1,
            created_at: now,
            updated_at: now,
            updated_by: None,
        };
        fakes.faqs.insert(&faq).await.expect("in-memory");
    }
}

/// One notice in each state: live (two severities), scheduled, ended, hidden.
async fn seed_notices(fakes: &InMemory) {
    use app_core::locale::Localized;
    use app_domain::{
        app_status::Platform,
        notices::{Notice, NoticeRepository, Severity},
    };
    use chrono::Duration;

    let now = fakes.clock.now();
    let rows = [
        (
            "New: dark mode",
            "নতুন: ডার্ক মোড",
            "Turn it on in **Settings → Appearance**.",
            "**সেটিংস → অ্যাপিয়ারেন্স** থেকে চালু করুন।",
            Severity::Info,
            vec![],
            -48,
            None,
            true,
        ),
        (
            "Payments are slow right now",
            "",
            "We are working on it. Your money is safe.",
            "",
            Severity::Critical,
            vec![],
            -1,
            Some(6),
            true,
        ),
        (
            "Holiday support hours",
            "",
            "Support answers from 10:00 to 16:00 during the holidays.",
            "",
            Severity::Warning,
            vec![Platform::Android, Platform::Ios],
            72,
            Some(240),
            true,
        ),
        (
            "Spring sale",
            "",
            "20% off every plan this week.",
            "",
            Severity::Info,
            vec![],
            -240,
            Some(-72),
            true,
        ),
        (
            "Draft: new pricing",
            "",
            "Coming soon.",
            "",
            Severity::Info,
            vec![],
            0,
            None,
            false,
        ),
    ];
    for (index, (title, title_bn, body, body_bn, severity, platforms, starts, ends, active)) in
        rows.into_iter().enumerate()
    {
        let created = now - Duration::hours(i64::try_from(index).unwrap_or(0) * 24);
        let notice = Notice {
            id: uuid::Uuid::now_v7(),
            title: Localized::new().with("en", title).with("bn", title_bn),
            body: Localized::new().with("en", body).with("bn", body_bn),
            image_url: None,
            severity,
            platforms,
            starts_at: now + Duration::hours(starts),
            ends_at: ends.map(|hours| now + Duration::hours(hours)),
            active,
            revision: 1,
            created_at: created,
            updated_at: created,
            updated_by: None,
        };
        fakes.notices.insert(&notice).await.expect("in-memory");
    }
}

/// Banners in each placement and state. The images are placeholders from
/// placehold.co, so they show only when the browser is online.
async fn seed_banners(fakes: &InMemory) {
    use app_core::locale::Localized;
    use app_domain::banners::{Banner, BannerLink, BannerRepository};
    use chrono::Duration;

    let now = fakes.clock.now();
    let rows = preview_banner_rows();
    for (
        index,
        (title, title_bn, placement, priority, link, platforms, starts, ends, active, clicks),
    ) in rows.into_iter().enumerate()
    {
        let created = now - Duration::hours(i64::try_from(index).unwrap_or(0) * 24);
        let image = |lang: &str| {
            format!(
                "https://placehold.co/1200x500/4f46e5/ffffff/png?text={}",
                title
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '+' })
                    .collect::<String>()
                    + if lang == "bn" { "+bn" } else { "" }
            )
        };
        let image_bn = if title_bn.is_empty() {
            String::new()
        } else {
            image("bn")
        };
        let banner = Banner {
            id: uuid::Uuid::now_v7(),
            title: Localized::new().with("en", title).with("bn", title_bn),
            image_url: Localized::new()
                .with("en", &image("en"))
                .with("bn", &image_bn),
            link: link.map(|link| BannerLink::parse(link).expect("seed link")),
            placement,
            priority,
            platforms,
            starts_at: now + Duration::hours(starts),
            ends_at: ends.map(|hours| now + Duration::hours(hours)),
            active,
            clicks,
            revision: 1,
            created_at: created,
            updated_at: created,
            updated_by: None,
        };
        fakes.banners.insert(&banner).await.expect("in-memory");
    }
}

/// Alt text (en, bn), placement, priority, link, platforms, start and end
/// in hours from now, shown, clicks.
type PreviewBannerRow = (
    &'static str,
    &'static str,
    app_domain::banners::Placement,
    u8,
    Option<&'static str>,
    Vec<app_domain::app_status::Platform>,
    i64,
    Option<i64>,
    bool,
    u64,
);

/// The preview's banners: live, scheduled and ended, in every placement.
fn preview_banner_rows() -> Vec<PreviewBannerRow> {
    use app_domain::{app_status::Platform, banners::Placement};

    vec![
        (
            "Pro plan: 20% off",
            "প্রো প্ল্যানে ২০% ছাড়",
            Placement::HomeTop,
            80,
            Some("app:plans/pro"),
            vec![],
            -24,
            Some(72),
            true,
            128,
        ),
        (
            "Invite friends",
            "",
            Placement::HomeTop,
            40,
            Some("https://example.com/invite"),
            vec![],
            -72,
            None,
            true,
            42,
        ),
        (
            "Rate us on the App Store",
            "",
            Placement::More,
            10,
            None,
            vec![Platform::Ios],
            -10,
            None,
            true,
            7,
        ),
        (
            "Eid offer",
            "",
            Placement::HomeFeed,
            60,
            Some("app:offers/eid"),
            vec![],
            48,
            Some(120),
            true,
            0,
        ),
        (
            "New year sale",
            "",
            Placement::HomeTop,
            90,
            None,
            vec![],
            -400,
            Some(-200),
            true,
            311,
        ),
    ]
}

/// A few images in the media library, uploaded by the owner, so the
/// library, the picker and "where used" have something to show.
async fn seed_media(fakes: &InMemory) {
    use app_domain::{
        media::{MediaEdit, MediaUse, NewImage, UploadResult, UsedIn},
        shared::Email,
    };

    let owner = fakes
        .admins
        .find_by_email(&Email::parse("owner@example.com").expect("email"))
        .await
        .expect("in-memory")
        .expect("the seeded owner")
        .actor();
    let rows = [
        (
            "summer-sale.png",
            "Summer sale banner",
            "Summer sale: half price this week",
            [79, 70, 229],
            [236, 72, 153],
        ),
        (
            "eid-offer.png",
            "Eid offer",
            "Eid offer on the Pro plan",
            [5, 150, 105],
            [250, 204, 21],
        ),
        (
            "app-update.png",
            "New version",
            "The app's new version on a phone",
            [14, 116, 144],
            [56, 189, 248],
        ),
        (
            "team-photo.png",
            "Team photo",
            "",
            [71, 85, 105],
            [203, 213, 225],
        ),
    ];
    let images = rows
        .iter()
        .map(|(name, _, _, from, to)| NewImage {
            original_name: (*name).to_owned(),
            bytes: gradient_png(480, 200, *from, *to),
        })
        .collect();
    let service = fakes.media_service();
    let results = service.upload(&owner, images).await.expect("seed media");
    for (result, (_, title, alt, _, _)) in results.iter().zip(rows) {
        let UploadResult::Added(item) = result else {
            continue;
        };
        let edit = MediaEdit {
            title: title.to_owned(),
            alt_text: alt.to_owned(),
        };
        service
            .update(&owner, item.id(), item.revision, edit)
            .await
            .expect("seed media title");
        if title == "Summer sale banner" {
            // Shown under "Where it is used"; its delete is refused.
            fakes.media_usage.set(
                &item.path(),
                vec![MediaUse {
                    used_in: UsedIn::Banner,
                    id: uuid::Uuid::nil(),
                    label: "Summer sale".into(),
                }],
            );
        }
    }
}

/// A left-to-right gradient as an uncompressed RGB PNG (stored deflate
/// blocks), so the preview needs no image crate.
fn gradient_png(width: u32, height: u32, from: [u8; 3], to: [u8; 3]) -> Vec<u8> {
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFF_u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
        out.extend(u32::try_from(data.len()).expect("chunk size").to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let crc = crc32(&out[start..]);
        out.extend(crc.to_be_bytes());
    }

    // Every row is the same: a filter byte (none), then the pixels.
    let mut row = vec![0];
    for x in 0..width {
        for channel in 0..3 {
            let (a, b) = (u32::from(from[channel]), u32::from(to[channel]));
            let value = (a * (width - 1 - x) + b * x) / (width - 1);
            row.push(u8::try_from(value).unwrap_or(u8::MAX));
        }
    }
    let raw = row.repeat(usize::try_from(height).expect("height"));
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(index + 1 == blocks.len()));
        let len = u16::try_from(block.len()).expect("block size");
        zlib.extend(len.to_le_bytes());
        zlib.extend((!len).to_le_bytes());
        zlib.extend(*block);
    }
    let (mut a, mut b) = (1_u32, 0_u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend(((b << 16) | a).to_be_bytes());

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]); // 8-bit RGB
    chunk(&mut png, *b"IHDR", &header);
    chunk(&mut png, *b"IDAT", &zlib);
    chunk(&mut png, *b"IEND", &[]);
    png
}
