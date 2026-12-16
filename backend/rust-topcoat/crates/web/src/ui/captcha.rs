//! The captcha at the end of a public form ([`app_domain::captcha`]).

use app_core::error::AppError;
use app_domain::captcha::{Challenge, SumChallenge};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{View, component, view},
};

use super::captcha_image::{HEIGHT, WIDTH, draw};
use crate::{
    app::auth::captcha,
    http::{ResultExt, to_http},
    state::state,
};

/// What the field sends. Add it to a form's input with `#[serde(flatten)]`.
#[derive(Debug, Default, Deserialize)]
pub struct CaptchaInput {
    #[serde(default)]
    pub captcha_token: String,
    #[serde(default)]
    pub captcha: String,
}

impl CaptchaInput {
    /// Whether the captcha is solved. Ask before anything else is done with the
    /// form, and show a new one after every answer: each works once.
    pub async fn is_solved(&self, cx: &Cx) -> Result<bool> {
        state(cx)
            .captcha
            .check(&self.captcha_token, &self.captcha)
            .await
            .or_http()
    }
}

pub struct CaptchaTexts {
    pub label: &'static str,
    /// For people who can't see the picture.
    pub alt: &'static str,
    pub error: &'static str,
}

pub const ENGLISH_CAPTCHA: CaptchaTexts = CaptchaTexts {
    label: "What is the answer?",
    alt: "A picture of a small sum",
    error: "That was not the answer, or it took too long. Solve the new one.",
};

/// Something new to solve, whichever captcha is used. `refresh` allows a
/// button for another one; it needs htmx, which the public site does not load.
#[component]
pub async fn captcha_field(
    cx: &Cx,
    #[default(&ENGLISH_CAPTCHA)] texts: &'static CaptchaTexts,
    #[default] wrong: bool,
    #[default(true)] refresh: bool,
) -> Result<impl View> {
    let challenge = state(cx).captcha.new_challenge();
    Ok(view! {
        match &challenge {
            Challenge::Sum(sum) => {
                sum_field(sum: sum, texts: texts, wrong: wrong, refresh: refresh)
            }
        }
    })
}

/// The picture of a sum and the box for its answer.
#[component]
async fn sum_field(
    cx: &Cx,
    sum: &SumChallenge,
    texts: &'static CaptchaTexts,
    wrong: bool,
    refresh: bool,
) -> Result<impl View> {
    let picture = draw(sum.sum).map_err(|error| to_http(AppError::internal(error)))?;
    let source = format!("data:image/png;base64,{}", STANDARD.encode(picture));
    Ok(view! {
        <div data-captcha="">
            <input type="hidden" name="captcha_token" value=(sum.token.as_str())>
            <label for="captcha" class="mb-1 block text-sm font-medium text-slate-700">(texts.label)</label>
            <div class="flex items-center gap-3">
                <img src=(source.as_str()) alt=(texts.alt) width=(WIDTH.to_string()) height=(HEIGHT.to_string()) class="h-14 w-auto rounded-lg ring-1 ring-slate-300">
                <input
                    id="captcha"
                    name="captcha"
                    type="text"
                    inputmode="numeric"
                    autocomplete="off"
                    maxlength="3"
                    required=""
                    aria-invalid=(if wrong { "true" } else { "false" })
                    class=(format!("w-full min-w-0 rounded-lg border-0 px-3 py-2.5 text-center text-lg shadow-sm ring-1 ring-inset focus:ring-2 focus:ring-brand-600 {}", if wrong { "ring-rose-400" } else { "ring-slate-300" }))
                >
            </div>
            if wrong {
                <p role="alert" class="mt-1 text-xs text-rose-600">(texts.error)</p>
            }
            if refresh {
                <button
                    type="button"
                    hx-get=(href!(captcha::fresh))
                    hx-target="closest [data-captcha]"
                    hx-swap="outerHTML"
                    class="py-2 text-xs font-medium text-slate-500 hover:text-slate-900"
                >
                    "Can't read it? Show another"
                </button>
            }
        </div>
    })
}
