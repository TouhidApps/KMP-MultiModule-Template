//! `GET /profile`: the signed-in admin's own account. Every admin may open
//! it; no permission is needed.
//!
//! Each card posts with htmx and swaps only itself. Email and password
//! changes ask for the current password; a new password signs out every
//! other session. See `docs/features/admin-profile.md`.

use app_core::error::{AppError, FieldErrors};
use app_domain::auth::{NewPassword, TwoFactorSetup, TwoFactorStatus};
use base64::Engine as _;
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
    let two_factor = TwoFactorCard::current(cx, None).await?;

    Ok(view! {
        page_header(title: "My profile", subtitle: Some("Your name, sign-in email, password and sessions."))
        <div class="grid gap-6 lg:grid-cols-2">
            name_card(name: admin.name.clone(), outcome: Outcome::None)
            email_card(email: admin.email.as_str().to_owned(), outcome: Outcome::None)
            password_card(outcome: Outcome::None)
            sessions_card(others: others, notice: None)
            <div class="lg:col-span-2">
                two_factor_card(card: two_factor)
            </div>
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
    Box::pin(fragment(cx, view! { password_card(outcome: outcome) })).await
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

// ------------------------------------------------------------ two-step sign-in

/// What the two-step card shows.
pub enum TwoFactorCard {
    Off {
        notice: Option<String>,
    },
    Setup {
        setup: TwoFactorSetup,
        error: Option<String>,
    },
    /// Right after set-up or "new codes": the codes, shown this once.
    Codes {
        codes: Vec<String>,
        notice: String,
    },
    On {
        codes_left: u64,
        outcome: Outcome,
    },
}

impl TwoFactorCard {
    async fn current(cx: &Cx, notice: Option<String>) -> Result<Self> {
        let status = state(cx).two_factor.status(signed_in(cx)).await.or_http()?;
        Ok(match status {
            TwoFactorStatus::Off => Self::Off { notice },
            TwoFactorStatus::On {
                recovery_codes_left,
            } => Self::On {
                codes_left: recovery_codes_left,
                outcome: notice.map_or(Outcome::None, Outcome::Saved),
            },
        })
    }
}

/// The QR code as an SVG data URI, so no markup is built from strings.
fn qr_data_uri(uri: &str) -> Result<String> {
    let code =
        qrcode::QrCode::new(uri.as_bytes()).map_err(|error| to_http(AppError::internal(error)))?;
    let svg = code
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .build();
    Ok(format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    ))
}

#[route(POST "./two-factor-start")]
pub async fn two_factor_start(cx: &Cx) -> Result<Response> {
    let setup = state(cx)
        .two_factor
        .begin_setup(signed_in(cx))
        .await
        .or_http()?;
    let card = TwoFactorCard::Setup { setup, error: None };
    // The card is a big view; box it rather than grow every handler's future.
    Box::pin(fragment(cx, view! { two_factor_card(card: card) })).await
}

#[derive(Debug, Deserialize)]
pub struct CodeForm {
    #[serde(default)]
    code: String,
}

#[route(POST "./two-factor-confirm")]
pub async fn two_factor_confirm(cx: &Cx, Form(form): Form<CodeForm>) -> Result<Response> {
    let admin = signed_in(cx);
    let two_factor = &state(cx).two_factor;
    let card = match two_factor.confirm_setup(admin, &form.code).await {
        Ok(codes) => TwoFactorCard::Codes {
            codes,
            notice: "Two-step sign-in is on.".to_owned(),
        },
        Err(AppError::Validation(fields)) => {
            match two_factor.pending_setup(admin).await.or_http()? {
                Some(setup) => TwoFactorCard::Setup {
                    setup,
                    error: fields.get("code").and_then(|m| m.first()).cloned(),
                },
                None => TwoFactorCard::current(cx, None).await?,
            }
        }
        Err(AppError::Conflict(message)) => TwoFactorCard::current(cx, Some(message)).await?,
        Err(other) => return Err(to_http(other)),
    };
    // The card is a big view; box it rather than grow every handler's future.
    Box::pin(fragment(cx, view! { two_factor_card(card: card) })).await
}

#[derive(Debug, Deserialize)]
pub struct PasswordOnlyForm {
    #[serde(default)]
    current_password: String,
}

#[route(POST "./two-factor-codes")]
pub async fn two_factor_codes(cx: &Cx, Form(form): Form<PasswordOnlyForm>) -> Result<Response> {
    let result = state(cx)
        .two_factor
        .regenerate_recovery_codes(signed_in(cx), &form.current_password)
        .await;
    let card = match result {
        Ok(codes) => TwoFactorCard::Codes {
            codes,
            notice: "New recovery codes made. The old ones no longer work.".to_owned(),
        },
        Err(error) => on_error(cx, error).await?,
    };
    // The card is a big view; box it rather than grow every handler's future.
    Box::pin(fragment(cx, view! { two_factor_card(card: card) })).await
}

#[derive(Debug, Deserialize)]
pub struct DisableForm {
    #[serde(default)]
    current_password: String,
    #[serde(default)]
    code: String,
}

#[route(POST "./two-factor-disable")]
pub async fn two_factor_disable(cx: &Cx, Form(form): Form<DisableForm>) -> Result<Response> {
    let result = state(cx)
        .two_factor
        .disable(signed_in(cx), &form.current_password, &form.code)
        .await;
    let card = match result {
        Ok(()) => TwoFactorCard::Off {
            notice: Some("Two-step sign-in is off.".to_owned()),
        },
        Err(error) => on_error(cx, error).await?,
    };
    // The card is a big view; box it rather than grow every handler's future.
    Box::pin(fragment(cx, view! { two_factor_card(card: card) })).await
}

/// Field errors stay on the "on" card; anything else is an HTTP error.
async fn on_error(cx: &Cx, error: AppError) -> Result<TwoFactorCard> {
    match error {
        AppError::Validation(fields) => {
            let codes_left = match state(cx).two_factor.status(signed_in(cx)).await.or_http()? {
                TwoFactorStatus::On {
                    recovery_codes_left,
                } => recovery_codes_left,
                TwoFactorStatus::Off => 0,
            };
            Ok(TwoFactorCard::On {
                codes_left,
                outcome: Outcome::Invalid(fields),
            })
        }
        AppError::Conflict(message) => TwoFactorCard::current(cx, Some(message)).await,
        other => Err(to_http(other)),
    }
}

#[component]
async fn two_factor_card(cx: &Cx, card: TwoFactorCard) -> Result<impl View> {
    let qr = match &card {
        TwoFactorCard::Setup { setup, .. } => Some(qr_data_uri(&setup.uri)?),
        _ => None,
    };
    let is_on = matches!(card, TwoFactorCard::On { .. } | TwoFactorCard::Codes { .. });

    Ok(view! {
        <section id="two-factor-card" class=(CARD)>
            <div class="flex items-start justify-between gap-3">
                <div>
                    <h2 class="text-lg font-semibold">"Two-step sign-in"</h2>
                    <p class="text-sm text-slate-500">"After your password, also ask for a code from an authenticator app on your phone."</p>
                </div>
                if is_on {
                    crate::ui::badge(label: "On", tone: Tone::Success)
                } else {
                    crate::ui::badge(label: "Off", tone: Tone::Neutral)
                }
            </div>
            match &card {
                TwoFactorCard::Off { notice } => {
                    if let Some(notice) = notice.as_deref() {
                        alert(message: notice, tone: Tone::Success)
                    }
                    <button
                        type="button"
                        hx-post=(href!(two_factor_start))
                        hx-target="#two-factor-card"
                        hx-swap="outerHTML"
                        class="rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2"
                    >"Set up two-step sign-in"</button>
                }
                TwoFactorCard::Setup { setup, error } => {
                    <ol class="list-decimal space-y-1 pl-5 text-sm text-slate-600">
                        <li>"Open an authenticator app (Google Authenticator, Microsoft Authenticator, 1Password, Aegis…)."</li>
                        <li>"Scan the QR code, or type the key by hand."</li>
                        <li>"Enter the 6-digit code the app shows."</li>
                    </ol>
                    <div class="flex flex-col gap-4 sm:flex-row sm:items-center">
                        if let Some(qr) = qr.as_deref() {
                            <img src=(qr) alt="QR code for your authenticator app" width="200" height="200" class="rounded-lg border border-slate-200 bg-white" />
                        }
                        <div class="min-w-0">
                            <p class="text-xs font-medium text-slate-500">"Key"</p>
                            <p class="font-mono text-sm break-all">(setup.secret.as_str())</p>
                        </div>
                    </div>
                    <form hx-post=(href!(two_factor_confirm)) hx-target="#two-factor-card" hx-swap="outerHTML" class="space-y-4">
                        text_field(label: "Code from the app", name: "code", error: error.as_deref(), required: true, autocomplete: Some("one-time-code"))
                        submit_button(label: "Turn on")
                    </form>
                }
                TwoFactorCard::Codes { codes, notice } => {
                    alert(message: notice.as_str(), tone: Tone::Success)
                    <div class="rounded-lg border border-amber-200 bg-amber-50 p-4">
                        <p class="mb-3 text-sm font-semibold text-amber-900">"Save these recovery codes now. They are shown only once."</p>
                        <p class="mb-3 text-sm text-amber-900">"Each one signs you in once if you lose your phone."</p>
                        <ul class="grid grid-cols-2 gap-2 font-mono text-sm">
                            #[key(code.as_str())]
                            for code in codes {
                                <li>(code.as_str())</li>
                            }
                        </ul>
                    </div>
                    <a href=(href!(index)) class="inline-flex text-sm font-medium text-brand-600 hover:text-brand-700">"I saved them"</a>
                }
                TwoFactorCard::On { codes_left, outcome } => {
                    if let Some(message) = outcome.saved() {
                        alert(message: message, tone: Tone::Success)
                    }
                    <p class="text-sm">
                        (codes_left.to_string()) " recovery codes left."
                        if *codes_left < 3 {
                            " Make new ones soon."
                        }
                    </p>
                    <div class="grid gap-6 md:grid-cols-2">
                        <form hx-post=(href!(two_factor_codes)) hx-target="#two-factor-card" hx-swap="outerHTML" class="space-y-3">
                            <h3 class="text-sm font-semibold">"New recovery codes"</h3>
                            text_field(label: "Current password", name: "current_password", input_type: "password", error: outcome.error("current_password"), required: true, autocomplete: Some("current-password"))
                            submit_button(label: "Make new codes")
                        </form>
                        <form hx-post=(href!(two_factor_disable)) hx-target="#two-factor-card" hx-swap="outerHTML" hx-confirm="Turn off two-step sign-in?" class="space-y-3">
                            <h3 class="text-sm font-semibold">"Turn off"</h3>
                            text_field(label: "Current password", name: "current_password", input_type: "password", error: outcome.error("current_password"), required: true, autocomplete: Some("current-password"))
                            text_field(label: "Code from the app, or a recovery code", name: "code", error: outcome.error("code"), required: true, autocomplete: Some("one-time-code"))
                            submit_button(label: "Turn off")
                        </form>
                    </div>
                }
            }
        </section>
    })
}
