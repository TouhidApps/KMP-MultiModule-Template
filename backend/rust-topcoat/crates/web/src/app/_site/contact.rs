//! The contact form. Messages arrive under Support → Feedback.
//!
//! - `GET /contact`: the form in the default language; `/bn/contact` in
//!   another one (`lang_or_slug/slug.rs`). `?view=app` hides the site frame.
//! - `POST /contact`: stores the message and redirects to `?sent=1`, so a
//!   reload can't send it twice. Mistakes show the form again as typed.
//!
//! No JavaScript and no CAPTCHA vendor. Against spam: a small sum to solve
//! ([`app_domain::captcha`]), the limits of [`app_domain::feedback`] per
//! address and email, and a trap field that people don't see. A message with the trap filled gets the same thanks and
//! is thrown away, so a bot learns nothing.
//!
//! The setting `feedback.contact_form` turns it off (`404`).

use app_core::{error::AppError, locale::Locale};
use app_domain::feedback::{FeedbackDevice, FeedbackInput, FeedbackSource, Sender};
use topcoat::{
    Result,
    context::Cx,
    router::{
        BodyLimit, StatusCode, content::Form, href, page, query_params, request::client_ip,
        response::Response, route,
    },
    view::{View, view},
};

use super::lang_or_slug::in_app_view;
use crate::{
    http::{fragment, navigate, to_http},
    state::state,
    ui::{CaptchaInput, ContactForm, TRAP_FIELD, contact_page, contact_path},
};

/// 5000 characters of any language, form-encoded, with room to spare so a
/// longer message gets a helpful answer.
const MAX_BODY_BYTES: usize = 256 * 1024;

/// `?sent=1` after a message was sent.
#[query_params(error = bad_request)]
pub struct SentQuery {
    sent: Option<String>,
}

/// The form or the thanks, from the query string.
pub fn form_from_query(cx: &Cx) -> Result<ContactForm> {
    Ok(ContactForm {
        sent: query_params::<SentQuery>(cx)?.sent.as_deref() == Some("1"),
        ..ContactForm::default()
    })
}

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let locale = state(cx).site.locales.default_locale().clone();
    let form = form_from_query(cx)?;
    let bare = in_app_view(cx)?;
    Ok(view! { contact_page(locale: locale, form: form, bare: bare) })
}

#[route(POST, with(BodyLimit::max(MAX_BODY_BYTES)))]
pub async fn send(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let app = state(cx);
    if !crate::ui::contact_form_on(cx).await? {
        return Err(to_http(AppError::NotFound));
    }
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };
    let locales = &app.site.locales;
    let locale = locales
        .find(&value("lang"))
        .unwrap_or(locales.default_locale())
        .clone();
    let bare = in_app_view(cx)?;
    let view_query = if bare { "&view=app" } else { "" };
    let thanks = format!("{}?sent=1{view_query}", contact_path(cx, &locale));
    if !value(TRAP_FIELD).trim().is_empty() {
        tracing::info!("a contact message with the trap field filled was dropped");
        return navigate(cx, &thanks);
    }

    let input = FeedbackInput {
        category: value("category"),
        message: value("message"),
        email: value("email"),
        device: FeedbackDevice {
            locale: Some(locale.to_string()),
            ..FeedbackDevice::default()
        },
    };
    let mut form = ContactForm {
        category: input.category.clone(),
        email: input.email.clone(),
        message: input.message.clone(),
        ..ContactForm::default()
    };
    let captcha = CaptchaInput {
        captcha_token: value("captcha_token"),
        captcha: value("captcha"),
    };
    if !captcha.is_solved(cx).await? {
        form.wrong_captcha = true;
        return show(cx, locale, form, bare, StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    let sender = Sender {
        address: client_ip(cx).map(|ip| ip.to_string()),
        ..Sender::default()
    };
    let status = match app
        .feedback
        .send(FeedbackSource::Website, &sender, input, None)
        .await
    {
        Ok(_) => return navigate(cx, &thanks),
        Err(AppError::Validation(fields)) => {
            form.errors = fields;
            StatusCode::UNPROCESSABLE_ENTITY
        }
        Err(AppError::RateLimited) => {
            form.limited = true;
            StatusCode::TOO_MANY_REQUESTS
        }
        Err(error) => return Err(to_http(error)),
    };
    show(cx, locale, form, bare, status).await
}

/// The form again, as typed.
async fn show(
    cx: &Cx,
    locale: Locale,
    form: ContactForm,
    bare: bool,
    status: StatusCode,
) -> Result<Response> {
    let mut response = Box::pin(fragment(
        cx,
        view! { contact_page(locale: locale, form: form, bare: bare) },
    ))
    .await?;
    *response.status_mut() = status;
    Ok(response)
}

/// The address the form posts to.
#[must_use]
pub fn action(cx: &Cx, bare: bool) -> String {
    let path = href!(send).resolve(cx);
    if bare {
        format!("{path}?view=app")
    } else {
        path
    }
}
