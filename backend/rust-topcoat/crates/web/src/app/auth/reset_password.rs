//! `GET /auth/reset-password?token=…` shows the new-password form (or an
//! "expired link" message); `POST` sets the password and returns to sign-in.

use app_core::error::{AppError, FieldErrors};
use app_domain::auth::{MIN_PASSWORD_CHARS, NewPassword};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    htmx::hx_request,
    router::{content::Form, href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{forgot_password, login};
use crate::{
    http::{ResultExt, fragment, navigate, to_http},
    state::state,
    ui::{CARD, TEXT_LINK, Tone, alert, auth_page, first_error, submit_button, text_field},
};

#[query_params(error = bad_request)]
pub struct ResetQuery {
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResetInput {
    token: String,
    password: String,
    password_confirmation: String,
}

/// What the form area shows.
enum Body<'a> {
    Form {
        token: &'a str,
        fields: &'a FieldErrors,
    },
    Expired,
}

/// A plain GET route rather than `#[page]`: the body borrows values built
/// here, so it is rendered right away.
#[route(GET)]
pub async fn page(cx: &Cx) -> Result<Response> {
    let token = query_params::<ResetQuery>(cx)?
        .token
        .clone()
        .unwrap_or_default();
    let valid = state(cx).password_reset.is_valid(&token).await.or_http()?;
    let fields = FieldErrors::new();
    let body = if valid {
        Body::Form {
            token: &token,
            fields: &fields,
        }
    } else {
        Body::Expired
    };

    fragment(cx, view! { screen(body: &body) }).await
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(input): Form<ResetInput>) -> Result<Response> {
    let password = NewPassword {
        password: &input.password,
        confirmation: &input.password_confirmation,
    };
    match state(cx)
        .password_reset
        .reset(&input.token, &password)
        .await
    {
        Ok(()) => {
            let url = format!("{}?notice=password-changed", href!(login::page).resolve(cx));
            navigate(cx, &url)
        }
        Err(AppError::Validation(fields)) => {
            let body = Body::Form {
                token: &input.token,
                fields: &fields,
            };
            respond(cx, &body).await
        }
        Err(AppError::NotFound) => respond(cx, &Body::Expired).await,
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
            Body::Form { token, fields } => {
                reset_form(token: token, fields: fields)
            }
            Body::Expired => {
                link_expired()
            }
        }
    })
}

#[component]
async fn screen(cx: &Cx, body: &Body<'_>) -> Result<impl View> {
    Ok(view! {
        auth_page(
            title: "Reset password",
            heading: "Choose a new password",
            subheading: Some("You'll be signed out on every device."),
            body_view(body: body)
            <p class="mt-6 text-center text-sm">
                <a href=(href!(login::page)) class=(TEXT_LINK)>"← Back to sign in"</a>
            </p>
        )
    })
}

#[component]
async fn reset_form(cx: &Cx, token: &str, fields: &FieldErrors) -> Result<impl View> {
    let hint = format!("At least {MIN_PASSWORD_CHARS} characters. A short sentence works well.");
    Ok(view! {
        <form
            method="post"
            action=(href!(submit))
            hx-post=(href!(submit))
            hx-swap="outerHTML"
            class=(CARD)
        >
            <input type="hidden" name="token" value=(token)>
            text_field(
                label: "New password",
                name: "password",
                input_type: "password",
                required: true,
                autocomplete: Some("new-password"),
                hint: Some(hint.as_str()),
                error: first_error(fields, "password"),
            )
            text_field(
                label: "Confirm new password",
                name: "password_confirmation",
                input_type: "password",
                required: true,
                autocomplete: Some("new-password"),
                error: first_error(fields, "password_confirmation"),
            )
            submit_button(label: "Save new password", full_width: true)
        </form>
    })
}

#[component]
async fn link_expired(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        <div class=(CARD)>
            alert(message: "This reset link has expired or was already used.", tone: Tone::Warning)
            <a href=(href!(forgot_password::page)) class=(TEXT_LINK)>"Send a new link"</a>
        </div>
    })
}
