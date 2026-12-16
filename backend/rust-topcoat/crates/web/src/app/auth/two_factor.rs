//! `GET /auth/two-factor`: the code step of two-step sign-in, after a correct
//! password or email code. `POST` checks the code from the authenticator app
//! (or a recovery code) and starts the session.
//!
//! The step lives in a `__Host-` `HttpOnly` cookie for 10 minutes and allows
//! five wrong codes; after that the admin starts again from the password.

use app_core::error::AppError;
use app_domain::login_analytics::{Method, Outcome};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, error::see_other, href, page, response::Response, route},
    view::{View, component, view},
};

use super::login;
use crate::{
    app::admin,
    auth::{clear_second_step, second_step_token, start_session},
    http::{ResultExt, fragment, navigate, to_http},
    sign_in_log,
    state::state,
    ui::{CARD, TEXT_LINK, Tone, alert, auth_page, submit_button, text_field},
};

const EXPIRED: &str = "expired";

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let open = match second_step_token(cx) {
        Some(token) => state(cx)
            .two_factor
            .second_step_is_open(&token)
            .await
            .or_http()?,
        None => false,
    };
    if !open {
        clear_second_step(cx);
        let url = format!("{}?failed={EXPIRED}", href!(login::page).resolve(cx));
        return Err(see_other(url).into());
    }

    Ok(view! {
        auth_page(title: "Two-step sign-in", heading: "Enter your code", subheading: Some("Open your authenticator app and enter the 6-digit code for this account."),
            code_form(error: None)
        )
    })
}

#[derive(Debug, Deserialize)]
pub struct CodeInput {
    #[serde(default)]
    code: String,
}

#[route(POST)]
pub async fn submit(cx: &Cx, Form(input): Form<CodeInput>) -> Result<Response> {
    let Some(token) = second_step_token(cx) else {
        return start_over(cx);
    };
    let two_factor = &state(cx).two_factor;
    // Asked first: the fifth wrong code ends the step.
    let whose = two_factor.second_step_admin(&token).await.or_http()?;
    let finished = two_factor.finish_second_step(&token, &input.code).await;
    if let (Err(error), Some(admin)) = (&finished, whose) {
        let outcome = match error {
            AppError::Validation(_) => Outcome::WrongDetails,
            other => Outcome::of_error(other),
        };
        sign_in_log::admin(cx, Method::TwoStep, outcome, admin.email.as_str()).await;
    }
    match finished {
        Ok(admin) => {
            clear_second_step(cx);
            start_session(cx, &admin, Method::TwoStep).await?;
            navigate(cx, &href!(admin::dashboard).resolve(cx))
        }
        Err(AppError::Validation(fields)) => {
            let message = fields
                .get("code")
                .and_then(|messages| messages.first())
                .cloned()
                .unwrap_or_default();
            fragment(cx, view! { code_form(error: Some(message.as_str())) }).await
        }
        Err(AppError::Unauthorized) => start_over(cx),
        Err(other) => Err(to_http(other)),
    }
}

fn start_over(cx: &Cx) -> Result<Response> {
    clear_second_step(cx);
    let url = format!("{}?failed={EXPIRED}", href!(login::page).resolve(cx));
    navigate(cx, &url)
}

#[component]
async fn code_form(cx: &Cx, error: Option<&str>) -> Result<impl View> {
    Ok(view! {
        <form method="post" action=(href!(submit)) hx-post=(href!(submit)) hx-swap="outerHTML" class=(CARD)>
            if let Some(error) = error {
                alert(message: error, tone: Tone::Danger)
            }
            text_field(
                label: "Code",
                name: "code",
                required: true,
                autocomplete: Some("one-time-code"),
                hint: Some("Lost your phone? Enter one of your recovery codes instead."),
            )
            submit_button(label: "Verify", full_width: true)
            <p class="text-center text-sm">
                <a href=(href!(login::page)) class=(TEXT_LINK)>"Start again"</a>
            </p>
        </form>
    })
}
