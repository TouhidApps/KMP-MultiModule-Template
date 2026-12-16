//! `GET /auth/login` shows the branded sign-in page; `POST /auth/login`
//! checks the password.
//!
//! The form posts with htmx and swaps only itself on failure. Without
//! JavaScript it falls back to a normal POST and a redirect.

use app_core::error::AppError;
use app_domain::login_analytics::{Method, Outcome};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    htmx::hx_request,
    router::{
        content::Form, error::see_other, href, page, query_params, response::Response, route,
    },
    view::{View, component, view},
};

use super::{forgot_password, register};
use crate::{
    app::admin,
    auth::{current_admin, finish_sign_in},
    http::{fragment, navigate, to_http},
    sign_in_log,
    state::state,
    ui::{
        CARD, CaptchaInput, SignInMethod, TEXT_LINK, Tone, alert, auth_page, captcha_field,
        sign_in_tabs, submit_button, text_field, welcome,
    },
};

const WRONG_CREDENTIALS: &str = "Email or password is incorrect.";
const NOT_ACTIVE: &str = "Your account is waiting for approval or has been disabled. \
                          Contact an administrator.";
/// `?failed=` after a wrong answer to the captcha.
const WRONG_CAPTCHA: &str = "captcha";
const PASSWORD_CHANGED: &str = "Password changed. Sign in with your new password.";
const STEP_EXPIRED: &str = "Two-step sign-in timed out or had too many wrong codes. Sign in again.";

#[query_params(error = bad_request)]
pub struct LoginQuery {
    failed: Option<String>,
    notice: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginInput {
    email: String,
    password: String,
    #[serde(flatten)]
    captcha: CaptchaInput,
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    if current_admin(cx).await?.is_some() {
        return Err(see_other(href!(admin::dashboard).resolve(cx)).into());
    }
    let query = query_params::<LoginQuery>(cx)?;
    let wrong_captcha = query.failed.as_deref() == Some(WRONG_CAPTCHA);
    let error = match query.failed.as_deref() {
        Some(WRONG_CAPTCHA) | None => None,
        Some("expired") => Some(STEP_EXPIRED),
        Some(_) => Some(WRONG_CREDENTIALS),
    };
    let notice = (query.notice.as_deref() == Some("password-changed")).then_some(PASSWORD_CHANGED);
    let app_name = state(cx).site.app_name.as_str();

    Ok(view! {
        auth_page(title: "Sign in", heading: welcome(app_name), subheading: Some("Sign in to continue."),
            sign_in_tabs(active: SignInMethod::Password)
            login_form(email: "", error: error, notice: notice, wrong_captcha: wrong_captcha)
            register_prompt()
        )
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(input): Form<LoginInput>) -> Result<Response> {
    if !input.captcha.is_solved(cx).await? {
        sign_in_log::admin(cx, Method::Password, Outcome::WrongCaptcha, &input.email).await;
        return Box::pin(wrong_captcha(cx, &input.email)).await;
    }
    match state(cx).auth.sign_in(&input.email, &input.password).await {
        Ok(admin) => finish_sign_in(cx, &admin, Method::Password).await,
        Err(error) => {
            let outcome = Outcome::of_error(&error);
            sign_in_log::admin(cx, Method::Password, outcome, &input.email).await;
            Box::pin(failed(cx, &input.email, error)).await
        }
    }
}

async fn wrong_captcha(cx: &Cx, email: &str) -> Result<Response> {
    if !hx_request(cx) {
        let url = format!("{}?failed={WRONG_CAPTCHA}", href!(page).resolve(cx));
        return navigate(cx, &url);
    }
    Box::pin(fragment(
        cx,
        view! { login_form(email: email, error: None, notice: None, wrong_captcha: true) },
    ))
    .await
}

async fn failed(cx: &Cx, email: &str, error: AppError) -> Result<Response> {
    let message = match &error {
        AppError::Unauthorized | AppError::Validation(_) => WRONG_CREDENTIALS.to_owned(),
        AppError::Forbidden => NOT_ACTIVE.to_owned(),
        AppError::RateLimited => error.public_message(),
        _ => return Err(to_http(error)),
    };
    if !hx_request(cx) {
        let url = format!("{}?failed=1", href!(page).resolve(cx));
        return navigate(cx, &url);
    }
    Box::pin(fragment(
        cx,
        view! { login_form(email: email, error: Some(message.as_str()), notice: None, wrong_captcha: false) },
    ))
    .await
}

#[component]
async fn login_form(
    cx: &Cx,
    email: &str,
    error: Option<&str>,
    notice: Option<&str>,
    wrong_captcha: bool,
) -> Result<impl View> {
    Ok(view! {
        <form
            method="post"
            action=(href!(submit))
            hx-post=(href!(submit))
            hx-swap="outerHTML"
            class=(CARD)
        >
            if let Some(notice) = notice {
                alert(message: notice, tone: Tone::Success)
            }
            if let Some(error) = error {
                alert(message: error, tone: Tone::Danger)
            }
            text_field(label: "Email", name: "email", value: email, input_type: "email", required: true, autocomplete: Some("username"))
            text_field(label: "Password", name: "password", input_type: "password", required: true, autocomplete: Some("current-password"))
            <div class="flex justify-end text-sm">
                <a href=(href!(forgot_password::page)) class=(TEXT_LINK)>"Forgot password?"</a>
            </div>
            captcha_field(wrong: wrong_captcha)
            submit_button(label: "Sign in", full_width: true)
        </form>
    })
}

/// "Don't have an account? Request access", when registration is on.
#[component]
pub async fn register_prompt(cx: &Cx) -> Result<impl View> {
    let enabled = state(cx).registration.is_enabled();
    Ok(view! {
        if enabled {
            <p class="mt-6 text-center text-sm text-slate-500">
                "Don't have an account? "
                <a href=(href!(register::page)) class=(TEXT_LINK)>"Request access"</a>
            </p>
        }
    })
}
