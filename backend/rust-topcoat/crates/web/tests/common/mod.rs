//! Test harness: the real router, in-memory repositories, no network and no
//! database. Each test builds its own [`TestApp`], so tests never share state.

#![allow(dead_code)]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use app_core::config::{AppEnv, Secret, SeedAdmin};
use app_domain::{
    access::{BuiltinRole, Role, RoleRepository},
    app_status::{Platform, ReleasePolicyInput},
    auth::{Admin, AdminRepository, AdminStatus, PasswordHasher},
    backups::BackupsService,
    rate_limits::RateLimitsService,
    shared::{Email, PermissionSet},
    testing::InMemory,
    web_analytics::WebAnalyticsService,
};
use app_web::landing_cache::LandingCache;
use app_web::{
    AppState, router,
    state::{Features, HealthCheck},
};
use async_trait::async_trait;
use http::{HeaderMap, Method, Request, StatusCode, header};
use topcoat::router::{Body, Router, to_bytes};
use uuid::Uuid;

pub const ADMIN_EMAIL: &str = "owner@example.com";
pub const VIEWER_EMAIL: &str = "viewer@example.com";
pub const PASSWORD: &str = "correct horse battery staple";

#[derive(Default)]
pub struct FakeHealth(pub AtomicBool);

#[async_trait]
impl HealthCheck for FakeHealth {
    async fn is_healthy(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct TestApp {
    pub router: Router,
    pub fakes: InMemory,
    pub health: Arc<FakeHealth>,
    /// The website's counts wait in this service's memory until a test
    /// saves them.
    pub web_analytics: Arc<WebAnalyticsService>,
    /// `/` from memory; tests run its check by hand.
    #[allow(dead_code)]
    pub landing_cache: Arc<LandingCache>,
    #[allow(dead_code)]
    pub rate_limits: Arc<RateLimitsService>,
    #[allow(dead_code)]
    pub backups: Arc<BackupsService>,
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
    /// The body as sent, for binary responses.
    pub bytes: Vec<u8>,
}

impl TestResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// The `name=value` part of the session cookie, ready to send back.
    pub fn session_cookie(&self) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find(|cookie| cookie.contains("session"))
            .and_then(|cookie| cookie.split(';').next())
            .map(str::to_owned)
    }

    /// The `name=value` part of the first cookie whose name contains `name`.
    #[allow(dead_code)]
    pub fn cookie_named(&self, name: &str) -> Option<String> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .map(|cookie| cookie.split(';').next().unwrap_or_default())
            .find(|pair| pair.split('=').next().unwrap_or_default().contains(name))
            .map(str::to_owned)
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).expect("response is JSON")
    }
}

impl TestApp {
    pub async fn new() -> Self {
        Self::with(InMemory::new()).await
    }

    pub async fn without_registration() -> Self {
        Self::with(InMemory::new().with_registration(false)).await
    }

    /// As in production, where search engines may index the public site.
    #[allow(dead_code)]
    pub async fn prod() -> Self {
        Self::with_env(InMemory::new(), AppEnv::Prod).await
    }

    async fn with(fakes: InMemory) -> Self {
        Self::with_env(fakes, AppEnv::Uat).await
    }

    async fn with_env(mut fakes: InMemory, env: AppEnv) -> Self {
        fakes.site.app_name = "KMP.BD".into();
        let health = Arc::new(FakeHealth(AtomicBool::new(true)));
        let settings = Arc::new(fakes.settings_service());
        let web_analytics = Arc::new(fakes.web_analytics_service(settings.clone()));
        let rate_limits = Arc::new(fakes.rate_limits_service(settings.clone()));
        let backups = Arc::new(fakes.backups_service(settings.clone()));
        let features = Features {
            backups: backups.clone(),
            users: Arc::new(fakes.users_service()),
            app_status: Arc::new(fakes.app_status_service()),
            settings: settings.clone(),
            web_analytics: web_analytics.clone(),
            login_analytics: Arc::new(fakes.login_analytics_service(settings.clone())),
            app_analytics: Arc::new(fakes.app_analytics_service(settings.clone())),
            app_errors: Arc::new(fakes.app_errors_service(settings.clone())),
            server_errors: Arc::new(fakes.server_errors_service(settings.clone())),
            outgoing_calls: Arc::new(fakes.outgoing_calls_service(settings.clone())),
            rate_limits: rate_limits.clone(),
            system_health: Arc::new(fakes.system_health_service()),
            features: fakes.shared_feature_service(),
            pages: Arc::new(fakes.pages_service()),
            legal: Arc::new(fakes.legal_service()),
            captcha: Arc::new(fakes.captcha_service()),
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
            health: health.clone(),
        };
        let state = AppState::new(env, fakes.auth_deps(), features).expect("state");
        state
            .auth
            .ensure_seed_admin(&SeedAdmin {
                email: ADMIN_EMAIL.into(),
                password: Secret::new(PASSWORD),
            })
            .await
            .expect("seed admin");

        let landing_cache = state.landing_cache.clone();
        Self {
            landing_cache,
            router: router(state),
            fakes,
            health,
            web_analytics,
            rate_limits,
            backups,
        }
    }

    /// As saved on the App status page.
    pub async fn set_store_url(&self, platform: Platform, store_url: &str) {
        let admin = self
            .fakes
            .add_admin("store@example.com", AdminStatus::Active)
            .await;
        self.fakes
            .app_status_service()
            .update_release_policy(
                &admin.actor(),
                platform,
                ReleasePolicyInput {
                    latest_version: "1.0.0".into(),
                    latest_build: 1,
                    min_supported_build: 1,
                    store_url: store_url.into(),
                    soft_update_enabled: true,
                    remind_after_hours: 24,
                    message: None,
                },
            )
            .await
            .unwrap();
    }

    pub async fn add_viewer(&self) -> Admin {
        let role = self.fakes.roles.get(BuiltinRole::Viewer.id());
        self.add_admin(VIEWER_EMAIL, role).await
    }

    /// An active admin, signing in with [`PASSWORD`], whose new custom role
    /// holds exactly `permissions`.
    pub async fn add_admin_with_permissions(&self, email: &str, permissions: &[&str]) -> Admin {
        let role = Role {
            id: Uuid::now_v7(),
            builtin: None,
            name: format!("Role for {email}"),
            description: String::new(),
            permissions: PermissionSet::from_keys(permissions.iter().copied()),
            created_at: chrono::Utc::now(),
        };
        self.fakes.roles.insert(&role).await.unwrap();
        self.add_admin(email, role).await
    }

    pub async fn add_admin(&self, email: &str, role: Role) -> Admin {
        let admin = Admin {
            id: Uuid::now_v7(),
            email: Email::parse(email).unwrap(),
            name: email.split('@').next().unwrap().into(),
            role,
            status: AdminStatus::Active,
            created_at: chrono::Utc::now(),
        };
        let hash = self.fakes.hasher.hash(PASSWORD).unwrap();
        self.fakes.admins.insert(&admin, &hash).await.unwrap();
        admin
    }

    pub async fn send(&self, request: Request<Body>) -> TestResponse {
        let response = self.router.handle(request).await;
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, usize::MAX).await.expect("read body");
        TestResponse {
            status: parts.status,
            headers: parts.headers,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            bytes: bytes.to_vec(),
        }
    }

    pub async fn get(&self, uri: &str, cookie: Option<&str>) -> TestResponse {
        self.send(request(Method::GET, uri, cookie, false, None))
            .await
    }

    pub async fn htmx_get(&self, uri: &str, cookie: Option<&str>) -> TestResponse {
        self.send(request(Method::GET, uri, cookie, true, None))
            .await
    }

    pub async fn post_form(
        &self,
        uri: &str,
        form: &str,
        cookie: Option<&str>,
        htmx: bool,
    ) -> TestResponse {
        let form = self.with_solved_sum(uri, form);
        self.send(request(Method::POST, uri, cookie, htmx, Some(&form)))
            .await
    }

    /// Forms with a sum send the right answer, unless the test sends its own.
    fn with_solved_sum(&self, uri: &str, form: &str) -> String {
        const FORMS: [&str; 5] = [
            "/auth/login",
            "/auth/register",
            "/auth/forgot-password",
            "/auth/email-code/send",
            "/contact",
        ];
        let path = uri.split('?').next().unwrap_or_default();
        if !FORMS.contains(&path) || form.contains("captcha=") {
            return form.to_owned();
        }
        let captcha = self.fakes.captcha_service();
        let challenge = captcha.new_sum();
        let (token, answer) = (challenge.token, challenge.sum.answer());
        format!("{form}&captcha_token={token}&captcha={answer}")
    }

    /// A `multipart/form-data` POST with one file part per `(field, file
    /// name, bytes)`, as a browser sends an upload form.
    pub async fn post_multipart(
        &self,
        uri: &str,
        files: &[(&str, &str, &[u8])],
        cookie: Option<&str>,
    ) -> TestResponse {
        const BOUNDARY: &str = "test-boundary-7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        for (field, file_name, bytes) in files {
            body.extend(
                format!(
                    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend(b"\r\n");
        }
        body.extend(format!("--{BOUNDARY}--\r\n").as_bytes());
        let mut builder = Request::builder()
            .method(Method::POST)
            .uri(format!("http://localhost{uri}"))
            .header(header::HOST, "localhost")
            .header("HX-Request", "true")
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            );
        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }
        self.send(builder.body(Body::from(body)).expect("valid request"))
            .await
    }

    /// A `multipart/form-data` API call, as the KMP app makes it: no
    /// cookies, text parts, then an optional `screenshot` file.
    #[allow(dead_code)]
    pub async fn api_multipart(
        &self,
        uri: &str,
        texts: &[(&str, &str)],
        screenshot: Option<&[u8]>,
        headers: &[(&str, &str)],
    ) -> TestResponse {
        self.api_multipart_file(
            uri,
            texts,
            screenshot.map(|bytes| ("screenshot", bytes)),
            headers,
        )
        .await
    }

    /// A `multipart/form-data` API call with texts and one file part.
    pub async fn api_multipart_file(
        &self,
        uri: &str,
        texts: &[(&str, &str)],
        file: Option<(&str, &[u8])>,
        headers: &[(&str, &str)],
    ) -> TestResponse {
        const BOUNDARY: &str = "api-boundary-7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        for (name, text) in texts {
            body.extend(
                format!(
                    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{text}\r\n"
                )
                .as_bytes(),
            );
        }
        if let Some((field, bytes)) = file {
            body.extend(
                format!(
                    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"screen.png\"\r\nContent-Type: image/png\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend(b"\r\n");
        }
        body.extend(format!("--{BOUNDARY}--\r\n").as_bytes());
        let mut builder = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header(header::CONTENT_LENGTH, body.len())
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            );
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        self.send(builder.body(Body::from(body)).expect("valid request"))
            .await
    }

    /// A JSON API call, as the KMP app makes it: no cookies, an optional
    /// `Authorization: Bearer` token.
    pub async fn api(
        &self,
        method: Method,
        uri: &str,
        body: Option<&serde_json::Value>,
        bearer: Option<&str>,
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = bearer {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match body {
            Some(json) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        self.send(builder.body(body).expect("valid request")).await
    }

    /// Signs in and returns the session cookie.
    pub async fn sign_in_as(&self, email: &str) -> String {
        let form = format!(
            "email={}&password={}",
            email.replace('@', "%40"),
            PASSWORD.replace(' ', "+")
        );
        let response = self.post_form("/auth/login", &form, None, false).await;
        assert_eq!(
            response.status,
            StatusCode::SEE_OTHER,
            "sign-in failed: {}",
            response.body
        );
        response.session_cookie().expect("a session cookie is set")
    }

    pub async fn sign_in(&self) -> String {
        self.sign_in_as(ADMIN_EMAIL).await
    }
}

fn request(
    method: Method,
    uri: &str,
    cookie: Option<&str>,
    htmx: bool,
    form: Option<&str>,
) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(format!("http://localhost{uri}"))
        .header(header::HOST, "localhost");
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    if htmx {
        builder = builder.header("HX-Request", "true");
    }
    let body = match form {
        Some(form) => {
            builder = builder.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
            Body::from(form.to_owned())
        }
        None => Body::empty(),
    };
    builder.body(body).expect("valid request")
}
