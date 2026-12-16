//! Password-less sign-in with a 6-digit code sent by email.
//!
//! - `GET  /auth/email-code`         step 1: ask for the email
//! - `POST /auth/email-code/send`    emails a code, shows step 2
//! - `POST /auth/email-code/again`   step 1 again, for a new code
//! - `POST /auth/email-code/verify`  checks the code and signs in
//!
//! Step 2 looks the same whether or not the email has an account.

use app_core::error::AppError;
use app_domain::{
    auth::CODE_TTL_MINUTES,
    login_analytics::{Method, Outcome},
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    htmx::hx_request,
    router::{content::Form, error::see_other, href, page, response::Response, route},
    view::{View, component, view},
};

use super::login::register_prompt;
use crate::{
    app::admin,
    auth::{current_admin, finish_sign_in},
    http::{fragment, to_http},
    sign_in_log,
    state::state,
    ui::{
        CARD, CaptchaInput, SignInMethod, TEXT_LINK, Tone, alert, auth_page, captcha_field,
        sign_in_tabs, submit_button, text_field, welcome,
    },
};

const WRONG_CODE: &str =
    "That code is wrong or has expired. Check the newest email, or send a new code.";

#[derive(Debug, Deserialize)]
pub struct SendInput {
    email: String,
    #[serde(flatten)]
    captcha: CaptchaInput,
}

#[derive(Debug, Deserialize)]
pub struct AgainInput {
    email: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyInput {
    email: String,
    #[serde(default)]
    code: String,
}

/// What the form area shows.
enum Step<'a> {
    Email {
        email: &'a str,
        error: Option<&'a str>,
        wrong_captcha: bool,
    },
    Code {
        email: &'a str,
        notice: Option<&'a str>,
        error: Option<&'a str>,
    },
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    if current_admin(cx).await?.is_some() {
        return Err(see_other(href!(admin::dashboard).resolve(cx)).into());
    }
    Ok(view! {
        screen(step: &Step::Email { email: "", error: None, wrong_captcha: false })
    })
}

#[route(POST "./send")]
pub async fn send(cx: &Cx, Form(input): Form<SendInput>) -> Result<Response> {
    let email = input.email.trim();
    if !input.captcha.is_solved(cx).await? {
        sign_in_log::admin(cx, Method::EmailCode, Outcome::WrongCaptcha, email).await;
        let step = Step::Email {
            email,
            error: None,
            wrong_captcha: true,
        };
        return respond(cx, &step).await;
    }
    let sent = state(cx).email_codes.send_code(email).await;
    let outcome = sent
        .as_ref()
        .map_or_else(Outcome::of_error, |()| Outcome::CodeSent);
    sign_in_log::admin(cx, Method::EmailCode, outcome, email).await;
    match sent {
        Ok(()) => {
            let notice = format!(
                "If {email} has an account, we emailed it a code. \
                 The code expires in {CODE_TTL_MINUTES} minutes."
            );
            let step = Step::Code {
                email,
                notice: Some(&notice),
                error: None,
            };
            respond(cx, &step).await
        }
        Err(AppError::Validation(_)) => {
            let error = Some("Enter a valid email address.");
            respond(
                cx,
                &Step::Email {
                    email,
                    error,
                    wrong_captcha: false,
                },
            )
            .await
        }
        Err(AppError::RateLimited) => {
            let message =
                "Too many codes requested. Wait a few minutes, or use the newest code we sent.";
            let step = Step::Code {
                email,
                notice: None,
                error: Some(message),
            };
            respond(cx, &step).await
        }
        Err(error) => Err(to_http(error)),
    }
}

/// A new code needs a new sum, so it starts at step 1, with the email filled
/// in.
#[route(POST "./again")]
pub async fn again(cx: &Cx, Form(input): Form<AgainInput>) -> Result<Response> {
    let email = input.email.trim();
    respond(
        cx,
        &Step::Email {
            email,
            error: None,
            wrong_captcha: false,
        },
    )
    .await
}

#[route(POST "./verify")]
pub async fn verify(cx: &Cx, Form(input): Form<VerifyInput>) -> Result<Response> {
    let email = input.email.trim();
    let checked = state(cx).email_codes.verify_code(email, &input.code).await;
    if let Err(error) = &checked {
        let outcome = Outcome::of_error(error);
        sign_in_log::admin(cx, Method::EmailCode, outcome, email).await;
    }
    match checked {
        Ok(admin) => finish_sign_in(cx, &admin, Method::EmailCode).await,
        Err(AppError::Unauthorized | AppError::Validation(_)) => {
            let step = Step::Code {
                email,
                notice: None,
                error: Some(WRONG_CODE),
            };
            respond(cx, &step).await
        }
        Err(error @ AppError::RateLimited) => {
            let message = error.public_message();
            let step = Step::Code {
                email,
                notice: None,
                error: Some(&message),
            };
            respond(cx, &step).await
        }
        Err(error) => Err(to_http(error)),
    }
}

/// htmx swaps only the form; a plain POST gets the whole page around it.
/// The render is boxed: a full page makes a large future.
async fn respond(cx: &Cx, step: &Step<'_>) -> Result<Response> {
    if hx_request(cx) {
        Box::pin(fragment(cx, view! { step_view(step: step) })).await
    } else {
        Box::pin(fragment(cx, view! { screen(step: step) })).await
    }
}

#[component]
async fn step_view(cx: &Cx, step: &Step<'_>) -> Result<impl View> {
    Ok(view! {
        match step {
            Step::Email { email, error, wrong_captcha } => {
                email_step(email: email, error: *error, wrong_captcha: *wrong_captcha)
            }
            Step::Code { email, notice, error } => {
                code_step(email: email, notice: *notice, error: *error)
            }
        }
    })
}

#[component]
async fn screen(cx: &Cx, step: &Step<'_>) -> Result<impl View> {
    let app_name = state(cx).site.app_name.as_str();
    Ok(view! {
        auth_page(
            title: "Sign in with a code",
            heading: welcome(app_name),
            subheading: Some("Sign in with a one-time code. No password needed."),
            sign_in_tabs(active: SignInMethod::EmailCode)
            step_view(step: step)
            register_prompt()
        )
    })
}

#[component]
async fn email_step(
    cx: &Cx,
    email: &str,
    error: Option<&str>,
    wrong_captcha: bool,
) -> Result<impl View> {
    Ok(view! {
        <form
            method="post"
            action=(href!(send))
            hx-post=(href!(send))
            hx-swap="outerHTML"
            class=(CARD)
        >
            if let Some(error) = error {
                alert(message: error, tone: Tone::Danger)
            }
            text_field(
                label: "Email",
                name: "email",
                value: email,
                input_type: "email",
                required: true,
                autocomplete: Some("username"),
                hint: Some("We'll email you a 6-digit code."),
            )
            captcha_field(wrong: wrong_captcha)
            submit_button(label: "Email me a code", full_width: true)
        </form>
    })
}

#[component]
async fn code_step(
    cx: &Cx,
    email: &str,
    notice: Option<&str>,
    error: Option<&str>,
) -> Result<impl View> {
    Ok(view! {
        <form
            method="post"
            action=(href!(verify))
            hx-post=(href!(verify))
            hx-swap="outerHTML"
            class=(CARD)
        >
            <div>
                <h2 class="text-sm font-semibold">"Enter the 6-digit code"</h2>
                <p class="mt-1 text-sm text-slate-500">
                    "Sent to " <span class="font-medium text-slate-700">(email)</span> ". "
                    <a href=(href!(page)) class=(TEXT_LINK)>"Use a different email"</a>
                </p>
            </div>
            if let Some(notice) = notice {
                alert(message: notice, tone: Tone::Info)
            }
            if let Some(error) = error {
                alert(message: error, tone: Tone::Danger)
            }
            <input type="hidden" name="email" value=(email)>
            <div>
                <label for="code" class="sr-only">"Code"</label>
                <input
                    id="code"
                    name="code"
                    type="text"
                    inputmode="numeric"
                    autocomplete="one-time-code"
                    pattern="[0-9 ]{6,7}"
                    maxlength="7"
                    placeholder="000000"
                    required=""
                    autofocus=""
                    class="block w-full rounded-lg border-0 px-3 py-3 text-center font-mono text-2xl tracking-[0.5em] shadow-sm ring-1 ring-slate-300 ring-inset placeholder:text-slate-300 focus:ring-2 focus:ring-brand-600 focus:ring-inset"
                >
            </div>
            submit_button(label: "Sign in", full_width: true)
            <button
                type="submit"
                formaction=(href!(again))
                formnovalidate=""
                hx-post=(href!(again))
                hx-target="closest form"
                hx-swap="outerHTML"
                class="w-full text-center text-sm font-medium text-slate-500 hover:text-slate-900"
            >
                "Didn't get it? Send a new code"
            </button>
        </form>
    })
}
