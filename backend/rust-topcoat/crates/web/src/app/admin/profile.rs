//! `GET /profile`: the signed-in admin's own account. Every admin may open
//! it; no permission is needed.
//!
//! Each card posts with htmx and swaps only itself. Email and password
//! changes ask for the current password; a new password signs out every
//! other session. See `docs/features/admin-profile.md`.

use app_core::error::{AppError, FieldErrors};
use app_domain::auth::NewPassword;
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    session,
    view::{View, component, view},
};

use crate::{
    auth::{session_key, signed_in},
    http::{ResultExt, fragment, to_http},
    state::state,
    ui::{Tone, alert, page_header, submit_button, text_field},
};

const CARD: &str = "space-y-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";

/// The current request's session, which profile changes keep signed in.
async fn current_session(cx: &Cx) -> Result<app_domain::auth::SessionKey> {
    session::token_hash(cx)
        .await?
        .map(|hash| session_key(&hash))
        .ok_or_else(|| to_http(AppError::Unauthorized))
}

/// What happened on the last submit, rendered inside the card.
#[derive(Debug, Default)]
pub enum Outcome {
    #[default]
    None,
    Saved(String),
    Invalid(FieldErrors),
}

impl Outcome {
    fn error(&self, field: &str) -> Option<&str> {
        match self {
            Self::Invalid(fields) => fields
                .get(field)
                .and_then(|messages| messages.first())
                .map(String::as_str),
            _ => None,
        }
    }

    fn saved(&self) -> Option<&str> {
        match self {
            Self::Saved(message) => Some(message),
            _ => None,
        }
    }

    /// Validation errors stay in the form; anything else is an HTTP error.
    fn from_result<T>(result: Result<T, AppError>, saved: &str) -> Result<Self> {
        match result {
            Ok(_) => Ok(Self::Saved(saved.to_owned())),
            Err(AppError::Validation(fields)) => Ok(Self::Invalid(fields)),
            Err(other) => Err(to_http(other)),
        }
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let admin = signed_in(cx);
    let others = state(cx)
        .profile
        .other_sessions(admin, &current_session(cx).await?)
        .await
        .or_http()?;

    Ok(view! {
        page_header(title: "My profile", subtitle: Some("Your name, sign-in email, password and sessions."))
        <div class="grid gap-6 lg:grid-cols-2">
            name_card(name: admin.name.clone(), outcome: Outcome::None)
            email_card(email: admin.email.as_str().to_owned(), outcome: Outcome::None)
            password_card(outcome: Outcome::None)
            sessions_card(others: others, notice: None)
        </div>
    })
}

// ----------------------------------------------------------------------- name

#[derive(Debug, Deserialize)]
pub struct NameForm {
    #[serde(default)]
    name: String,
}

#[route(POST "./name")]
pub async fn save_name(cx: &Cx, Form(form): Form<NameForm>) -> Result<Response> {
    let result = state(cx).profile.rename(signed_in(cx), &form.name).await;
    let name = match &result {
        Ok(admin) => admin.name.clone(),
        Err(_) => form.name.clone(),
    };
    let outcome = Outcome::from_result(result, "Name saved.")?;
    fragment(cx, view! { name_card(name: name, outcome: outcome) }).await
}

#[component]
async fn name_card(cx: &Cx, name: String, outcome: Outcome) -> Result<impl View> {
    Ok(view! {
        <form hx-post=(href!(save_name)) hx-swap="outerHTML" class=(CARD)>
            <h2 class="text-lg font-semibold">"Name"</h2>
            if let Some(message) = outcome.saved() {
                alert(message: message, tone: Tone::Success)
            }
            text_field(label: "Your name", name: "name", value: name.as_str(), error: outcome.error("name"), required: true, autocomplete: Some("name"))
            submit_button(label: "Save name")
        </form>
    })
}

// ---------------------------------------------------------------------- email

#[derive(Debug, Deserialize)]
pub struct EmailForm {
    #[serde(default)]
    email: String,
    #[serde(default)]
    current_password: String,
}

#[route(POST "./email")]
pub async fn save_email(cx: &Cx, Form(form): Form<EmailForm>) -> Result<Response> {
    let result = state(cx)
        .profile
        .change_email(signed_in(cx), &form.current_password, &form.email)
        .await;
    let email = match &result {
        Ok(admin) => admin.email.as_str().to_owned(),
        Err(_) => form.email.clone(),
    };
    let outcome = Outcome::from_result(
        result,
        "Email changed. Sign in with the new address from now on.",
    )?;
    fragment(cx, view! { email_card(email: email, outcome: outcome) }).await
}

#[component]
async fn email_card(cx: &Cx, email: String, outcome: Outcome) -> Result<impl View> {
    Ok(view! {
        <form hx-post=(href!(save_email)) hx-swap="outerHTML" class=(CARD)>
            <div>
                <h2 class="text-lg font-semibold">"Email"</h2>
                <p class="text-sm text-slate-500">"Used to sign in and for sign-in codes. Your old address is told about the change."</p>
            </div>
            if let Some(message) = outcome.saved() {
                alert(message: message, tone: Tone::Success)
            }
            text_field(label: "Email", name: "email", value: email.as_str(), input_type: "email", error: outcome.error("email"), required: true, autocomplete: Some("email"))
            text_field(label: "Current password", name: "current_password", input_type: "password", error: outcome.error("current_password"), required: true, autocomplete: Some("current-password"))
            submit_button(label: "Change email")
        </form>
    })
}

// ------------------------------------------------------------------- password

#[derive(Debug, Deserialize)]
pub struct PasswordForm {
    #[serde(default)]
    current_password: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    password_confirmation: String,
}

#[route(POST "./password")]
pub async fn save_password(cx: &Cx, Form(form): Form<PasswordForm>) -> Result<Response> {
    let current = current_session(cx).await?;
    let result = state(cx)
        .profile
        .change_password(
            signed_in(cx),
            &form.current_password,
            &NewPassword {
                password: &form.password,
                confirmation: &form.password_confirmation,
            },
            &current,
        )
        .await;
    let outcome = Outcome::from_result(
        result,
        "Password changed. Your other sessions were signed out.",
    )?;
    fragment(cx, view! { password_card(outcome: outcome) }).await
}

/// Never re-fills a password field, even after an error.
#[component]
async fn password_card(cx: &Cx, outcome: Outcome) -> Result<impl View> {
    Ok(view! {
        <form hx-post=(href!(save_password)) hx-swap="outerHTML" class=(CARD)>
            <div>
                <h2 class="text-lg font-semibold">"Password"</h2>
                <p class="text-sm text-slate-500">"At least 12 characters. Changing it signs you out everywhere else."</p>
            </div>
            if let Some(message) = outcome.saved() {
                alert(message: message, tone: Tone::Success)
            }
            text_field(label: "Current password", name: "current_password", input_type: "password", error: outcome.error("current_password"), required: true, autocomplete: Some("current-password"))
            text_field(label: "New password", name: "password", input_type: "password", error: outcome.error("password"), required: true, autocomplete: Some("new-password"))
            text_field(label: "Repeat the new password", name: "password_confirmation", input_type: "password", error: outcome.error("password_confirmation"), required: true, autocomplete: Some("new-password"))
            submit_button(label: "Change password")
        </form>
    })
}

// ------------------------------------------------------------------- sessions

#[route(POST "./sign-out-others")]
pub async fn sign_out_others(cx: &Cx) -> Result<Response> {
    let current = current_session(cx).await?;
    let removed = state(cx)
        .profile
        .sign_out_others(signed_in(cx), &current)
        .await
        .or_http()?;
    let notice = match removed {
        0 => "No other sessions were open.".to_owned(),
        1 => "Signed out 1 other session.".to_owned(),
        count => format!("Signed out {count} other sessions."),
    };
    fragment(cx, view! { sessions_card(others: 0, notice: Some(notice)) }).await
}

#[component]
async fn sessions_card(cx: &Cx, others: u64, notice: Option<String>) -> Result<impl View> {
    let summary = match others {
        0 => "You are signed in only here.".to_owned(),
        1 => "You are also signed in on 1 other browser or device.".to_owned(),
        count => format!("You are also signed in on {count} other browsers or devices."),
    };
    Ok(view! {
        <section id="sessions-card" class=(CARD)>
            <div>
                <h2 class="text-lg font-semibold">"Sessions"</h2>
                <p class="text-sm text-slate-500">(summary)</p>
            </div>
            if let Some(notice) = notice.as_deref() {
                alert(message: notice, tone: Tone::Success)
            }
            <button
                type="button"
                hx-post=(href!(sign_out_others))
                hx-target="#sessions-card"
                hx-swap="outerHTML"
                hx-confirm="Sign out every other browser and device?"
                disabled=(others == 0)
                class="w-full rounded-lg px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-50 sm:w-auto sm:py-2"
            >
                "Sign out other sessions"
            </button>
        </section>
    })
}
