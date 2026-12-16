//! `GET /auth/register` and `POST /auth/register`: request an admin account.
//!
//! New accounts wait for an existing admin's approval (`/admins`). Set
//! `REGISTRATION_ENABLED=false` to turn this page off (it then returns 404).

use app_core::error::{AppError, FieldErrors};
use app_domain::auth::{MIN_PASSWORD_CHARS, NewPassword, Registration};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    htmx::hx_request,
    router::{content::Form, error::not_found, href, response::Response, route},
    view::{View, component, view},
};

use super::login;
use crate::{
    http::{fragment, to_http},
    state::state,
    ui::{
        CARD, CaptchaInput, TEXT_LINK, Tone, alert, auth_page, captcha_field, first_error,
        submit_button, text_field,
    },
};

#[derive(Debug, Default, Deserialize)]
pub struct RegisterInput {
    name: String,
    email: String,
    password: String,
    password_confirmation: String,
    #[serde(flatten)]
    captcha: CaptchaInput,
}

/// What the form area shows.
enum Body<'a> {
    Form {
        input: &'a RegisterInput,
        fields: &'a FieldErrors,
        error: Option<&'a str>,
        wrong_captcha: bool,
    },
    Received {
        email: &'a str,
    },
}

/// A plain GET route rather than `#[page]`: the body borrows values built
/// here, so it is rendered right away.
#[route(GET)]
pub async fn page(cx: &Cx) -> Result<Response> {
    if !state(cx).registration.is_enabled() {
        return Err(not_found().into());
    }
    let empty = RegisterInput::default();
    let fields = FieldErrors::new();
    let body = Body::Form {
        input: &empty,
        fields: &fields,
        error: None,
        wrong_captcha: false,
    };
    fragment(cx, view! { screen(body: &body) }).await
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(input): Form<RegisterInput>) -> Result<Response> {
    // Off: the service answers `404`.
    if state(cx).registration.is_enabled() && !input.captcha.is_solved(cx).await? {
        let body = Body::Form {
            input: &input,
            fields: &FieldErrors::new(),
            error: None,
            wrong_captcha: true,
        };
        return respond(cx, &body).await;
    }
    let registration = Registration {
        name: &input.name,
        email: &input.email,
        password: NewPassword {
            password: &input.password,
            confirmation: &input.password_confirmation,
        },
    };
    match state(cx).registration.register(&registration).await {
        Ok(()) => {
            let email = input.email.trim();
            respond(cx, &Body::Received { email }).await
        }
        Err(AppError::Validation(fields)) => {
            let body = Body::Form {
                input: &input,
                fields: &fields,
                error: None,
                wrong_captcha: false,
            };
            respond(cx, &body).await
        }
        Err(error @ AppError::RateLimited) => {
            let message = error.public_message();
            let fields = FieldErrors::new();
            let body = Body::Form {
                input: &input,
                fields: &fields,
                error: Some(&message),
                wrong_captcha: false,
            };
            respond(cx, &body).await
        }
        Err(AppError::NotFound) => Err(not_found().into()),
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
            Body::Form { input, fields, error, wrong_captcha } => {
                register_form(input: input, fields: fields, error: *error, wrong_captcha: *wrong_captcha)
            }
            Body::Received { email } => {
                request_received(email: email)
            }
        }
    })
}

#[component]
async fn screen(cx: &Cx, body: &Body<'_>) -> Result<impl View> {
    let app_name = state(cx).site.app_name.as_str();
    let heading = format!("Join the {app_name} admin panel");
    Ok(view! {
        auth_page(
            title: "Request access",
            heading: heading,
            subheading: Some("An administrator approves new accounts before they can sign in."),
            body_view(body: body)
            <p class="mt-6 text-center text-sm text-slate-500">
                "Already have an account? "
                <a href=(href!(login::page)) class=(TEXT_LINK)>"Sign in"</a>
            </p>
        )
    })
}

#[component]
async fn register_form(
    cx: &Cx,
    input: &RegisterInput,
    fields: &FieldErrors,
    error: Option<&str>,
    wrong_captcha: bool,
) -> Result<impl View> {
    let hint = format!("At least {MIN_PASSWORD_CHARS} characters. A short sentence works well.");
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
            text_field(label: "Full name", name: "name", value: input.name.as_str(), required: true, autocomplete: Some("name"), error: first_error(fields, "name"))
            text_field(label: "Work email", name: "email", value: input.email.as_str(), input_type: "email", required: true, autocomplete: Some("email"), error: first_error(fields, "email"))
            text_field(
                label: "Password",
                name: "password",
                input_type: "password",
                required: true,
                autocomplete: Some("new-password"),
                hint: Some(hint.as_str()),
                error: first_error(fields, "password"),
            )
            text_field(
                label: "Confirm password",
                name: "password_confirmation",
                input_type: "password",
                required: true,
                autocomplete: Some("new-password"),
                error: first_error(fields, "password_confirmation"),
            )
            captcha_field(wrong: wrong_captcha)
            submit_button(label: "Request access", full_width: true)
        </form>
    })
}

#[component]
async fn request_received(cx: &Cx, email: &str) -> Result<impl View> {
    let message = format!(
        "Request received. We'll email {email} when an administrator approves your account."
    );
    Ok(view! {
        <div class=(CARD)>
            <h2 class="text-sm font-semibold">"Thanks for signing up"</h2>
            alert(message: message.as_str(), tone: Tone::Success)
        </div>
    })
}
