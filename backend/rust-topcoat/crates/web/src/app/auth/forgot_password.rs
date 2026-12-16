//! `GET /auth/forgot-password` asks for an email; `POST` emails a reset link.
//!
//! The answer is the same whether or not the email has an account.

use app_core::error::AppError;
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    htmx::hx_request,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};

use super::login;
use crate::{
    http::{fragment, to_http},
    state::state,
    ui::{
        CARD, CaptchaInput, TEXT_LINK, Tone, alert, auth_page, captcha_field, submit_button,
        text_field,
    },
};

#[derive(Debug, Deserialize)]
pub struct ForgotInput {
    email: String,
    #[serde(flatten)]
    captcha: CaptchaInput,
}

/// What the form area shows.
enum Body<'a> {
    Form {
        email: &'a str,
        error: Option<&'a str>,
        wrong_captcha: bool,
    },
    Sent {
        email: &'a str,
    },
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        screen(body: &Body::Form { email: "", error: None, wrong_captcha: false })
    })
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(input): Form<ForgotInput>) -> Result<Response> {
    let email = input.email.trim();
    if !input.captcha.is_solved(cx).await? {
        let body = Body::Form {
            email,
            error: None,
            wrong_captcha: true,
        };
        return respond(cx, &body).await;
    }
    match state(cx).password_reset.request_link(email).await {
        Ok(()) => respond(cx, &Body::Sent { email }).await,
        Err(AppError::Validation(_)) => {
            let error = Some("Enter a valid email address.");
            respond(
                cx,
                &Body::Form {
                    email,
                    error,
                    wrong_captcha: false,
                },
            )
            .await
        }
        Err(error @ AppError::RateLimited) => {
            let message = error.public_message();
            let error = Some(message.as_str());
            respond(
                cx,
                &Body::Form {
                    email,
                    error,
                    wrong_captcha: false,
                },
            )
            .await
        }
        Err(error) => Err(to_http(error)),
    }
}

/// htmx swaps only the form; a plain POST gets the whole page around it.
/// The render is boxed: a full page makes a large future.
async fn respond(cx: &Cx, body: &Body<'_>) -> Result<Response> {
    if hx_request(cx) {
        Box::pin(fragment(cx, view! { body_view(body: body) })).await
    } else {
        Box::pin(fragment(cx, view! { screen(body: body) })).await
    }
}

#[component]
async fn body_view(cx: &Cx, body: &Body<'_>) -> Result<impl View> {
    Ok(view! {
        match body {
            Body::Form { email, error, wrong_captcha } => {
                forgot_form(email: email, error: *error, wrong_captcha: *wrong_captcha)
            }
            Body::Sent { email } => {
                link_sent(email: email)
            }
        }
    })
}

#[component]
async fn screen(cx: &Cx, body: &Body<'_>) -> Result<impl View> {
    Ok(view! {
        auth_page(
            title: "Forgot password",
            heading: "Forgot your password?",
            subheading: Some("Enter your email and we'll send you a link to choose a new one."),
            body_view(body: body)
            <p class="mt-6 text-center text-sm">
                <a href=(href!(login::page)) class=(TEXT_LINK)>"← Back to sign in"</a>
            </p>
        )
    })
}

#[component]
async fn forgot_form(
    cx: &Cx,
    email: &str,
    error: Option<&str>,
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
            if let Some(error) = error {
                alert(message: error, tone: Tone::Danger)
            }
            text_field(label: "Email", name: "email", value: email, input_type: "email", required: true, autocomplete: Some("username"))
            captcha_field(wrong: wrong_captcha)
            submit_button(label: "Send reset link", full_width: true)
        </form>
    })
}

#[component]
async fn link_sent(cx: &Cx, email: &str) -> Result<impl View> {
    let message = format!(
        "If {email} has an account, we emailed it a link to reset your password. \
         The link expires in 30 minutes."
    );
    Ok(view! {
        <div class=(CARD)>
            <h2 class="text-sm font-semibold">"Check your email"</h2>
            alert(message: message.as_str(), tone: Tone::Success)
            <p class="text-xs text-slate-500">"No email? Check your spam folder, or try again in a few minutes."</p>
        </div>
    })
}
