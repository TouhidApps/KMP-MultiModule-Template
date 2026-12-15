//! The message above an htmx form after a submit: "Saved.", a conflict
//! (someone else saved first), or "check the fields".

use app_core::error::{AppError, FieldErrors};
use topcoat::{
    Result,
    context::Cx,
    view::{View, component, view},
};

use super::{Tone, alert};
use crate::http::to_http;

/// What the form shows above its fields after a submit.
#[derive(Debug, Default)]
pub enum FormNotice {
    #[default]
    None,
    Saved,
    /// Not a field problem, such as someone else saving first.
    Problem(String),
}

/// Field errors stay in the form, a conflict becomes a [`FormNotice`],
/// anything else an HTTP error.
pub fn form_outcome(error: AppError) -> Result<(FieldErrors, FormNotice)> {
    match error {
        AppError::Validation(fields) => Ok((fields, FormNotice::None)),
        AppError::Conflict(message) => Ok((FieldErrors::new(), FormNotice::Problem(message))),
        other => Err(to_http(other)),
    }
}

#[component]
pub async fn form_status(cx: &Cx, notice: &FormNotice, errors: &FieldErrors) -> Result<impl View> {
    let has_errors = !errors.is_empty();
    Ok(view! {
        match notice {
            FormNotice::Saved => alert(message: "Saved.", tone: Tone::Success),
            FormNotice::Problem(message) => alert(message: message.as_str(), tone: Tone::Danger),
            FormNotice::None => {
                if has_errors {
                    alert(message: "Check the fields marked in red; a red dot marks a language with a problem.", tone: Tone::Danger)
                }
            }
        }
    })
}
