//! The website's contact form (`app/_site/contact.rs`), in English and
//! Bangla. Add a language by adding a [`Texts`]; one without texts shows the
//! English form.

use app_core::{error::FieldErrors, locale::Locale};
use app_domain::feedback::{
    FeedbackCategory, MAX_MESSAGE_CHARS, MIN_MESSAGE_CHARS, settings::CONTACT_FORM,
};
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{View, component, view},
};

use super::{
    CTA, CaptchaTexts, ENGLISH_CAPTCHA, Seo, Tone, alert, captcha_field, language_tabs,
    select_field, site_page, text_field, textarea_field,
};
use crate::{app::_site, http::ResultExt, state::state};

/// The trap: people don't see this field, bots fill it.
pub const TRAP_FIELD: &str = "website";

/// What the form shows: as typed after a mistake, or the thanks.
#[derive(Debug, Clone, Default)]
pub struct ContactForm {
    pub category: String,
    pub email: String,
    pub message: String,
    pub errors: FieldErrors,
    /// Too many messages from here.
    pub limited: bool,
    /// The sum was not solved.
    pub wrong_captcha: bool,
    pub sent: bool,
}

struct Texts {
    lang: &'static str,
    title: &'static str,
    intro: &'static str,
    /// For search engines.
    description: &'static str,
    topic: &'static str,
    choose: &'static str,
    /// In [`FeedbackCategory::ALL`] order.
    topics: [&'static str; 6],
    email: &'static str,
    email_hint: &'static str,
    message: &'static str,
    send: &'static str,
    topic_error: &'static str,
    email_error: &'static str,
    message_error: &'static str,
    limited: &'static str,
    captcha: CaptchaTexts,
    sent_title: &'static str,
    sent: &'static str,
    another: &'static str,
}

const ENGLISH: Texts = Texts {
    lang: "en",
    title: "Contact us",
    intro: "A question, a problem or an idea? Write to us and we'll answer by email.",
    description: "Write to us with a question, a problem or an idea.",
    topic: "Topic",
    choose: "Choose a topic",
    topics: [
        "Something doesn't work",
        "An idea",
        "A question",
        "A complaint",
        "Praise",
        "Something else",
    ],
    email: "Your email",
    email_hint: "Only used to answer you.",
    message: "Message",
    send: "Send message",
    topic_error: "Choose a topic.",
    email_error: "Enter a valid email address.",
    message_error: "Write between 5 and 5000 characters.",
    limited: "Too many messages were sent from here. Please try again in an hour.",
    captcha: ENGLISH_CAPTCHA,
    sent_title: "Thank you!",
    sent: "We got your message and will answer by email if needed.",
    another: "Send another message",
};

const BANGLA: Texts = Texts {
    lang: "bn",
    title: "যোগাযোগ করুন",
    intro: "প্রশ্ন, সমস্যা বা পরামর্শ আছে? আমাদের লিখুন, আমরা ইমেইলে উত্তর দেব।",
    description: "প্রশ্ন, সমস্যা বা পরামর্শ জানিয়ে আমাদের লিখুন।",
    topic: "বিষয়",
    choose: "একটি বিষয় বেছে নিন",
    topics: ["কিছু কাজ করছে না", "পরামর্শ", "প্রশ্ন", "অভিযোগ", "প্রশংসা", "অন্যান্য"],
    email: "আপনার ইমেইল",
    email_hint: "শুধু আপনাকে উত্তর দিতে ব্যবহার করা হবে।",
    message: "বার্তা",
    send: "বার্তা পাঠান",
    topic_error: "একটি বিষয় বেছে নিন।",
    email_error: "সঠিক ইমেইল ঠিকানা দিন।",
    message_error: "৫ থেকে ৫০০০ অক্ষরের মধ্যে লিখুন।",
    limited: "এখান থেকে অনেক বার্তা পাঠানো হয়েছে। এক ঘণ্টা পরে আবার চেষ্টা করুন।",
    captcha: CaptchaTexts {
        label: "উত্তর কত?",
        alt: "একটি ছোট অঙ্কের ছবি",
        error: "উত্তর ঠিক হয়নি, বা সময় শেষ। নতুন অঙ্কটির উত্তর দিন।",
    },
    sent_title: "ধন্যবাদ!",
    sent: "আমরা আপনার বার্তা পেয়েছি। প্রয়োজন হলে ইমেইলে উত্তর দেব।",
    another: "আরেকটি বার্তা পাঠান",
};

fn exact_texts(locale: &Locale) -> Option<&'static Texts> {
    [&ENGLISH, &BANGLA]
        .into_iter()
        .find(|texts| texts.lang == locale.as_str())
}

/// Whether admins have the form on (the setting `feedback.contact_form`).
pub async fn contact_form_on(cx: &Cx) -> Result<bool> {
    let settings = state(cx).settings.snapshot().await.or_http()?;
    Ok(settings.bool(&CONTACT_FORM))
}

/// `/contact`, or `/bn/contact` for another language.
#[must_use]
pub fn contact_path(cx: &Cx, locale: &Locale) -> String {
    if locale == state(cx).site.locales.default_locale() {
        href!(_site::contact::page).resolve(cx)
    } else {
        _site::lang_or_slug::page_path(cx, "contact", locale)
    }
}

/// The offered languages the form is written in, with their page. The
/// default language always has one.
#[must_use]
pub fn contact_translations(cx: &Cx) -> Vec<(Locale, String)> {
    let locales = &state(cx).site.locales;
    locales
        .all()
        .iter()
        .filter(|locale| *locale == locales.default_locale() || exact_texts(locale).is_some())
        .map(|locale| (locale.clone(), contact_path(cx, locale)))
        .collect()
}

/// The whole page in `locale`; `404` when the form is off.
#[component]
pub async fn contact_page(
    cx: &Cx,
    locale: Locale,
    form: ContactForm,
    bare: bool,
) -> Result<impl View> {
    if !contact_form_on(cx).await? {
        return Err(crate::http::to_http(app_core::error::AppError::NotFound));
    }
    let texts = exact_texts(&locale).unwrap_or(&ENGLISH);
    let translations = contact_translations(cx);
    let alternates: Vec<(String, String)> = if translations.len() > 1 {
        translations
            .iter()
            .map(|(other, path)| (other.to_string(), path.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let path = contact_path(cx, &locale);
    let again = if bare {
        format!("{path}?view=app")
    } else {
        path.clone()
    };

    Ok(view! {
        site_page(
            title: texts.title,
            seo: Seo { description: texts.description, path: &path, alternates: &alternates },
            lang: Some(texts.lang),
            bare: bare,
            <section class="mx-auto max-w-xl px-4 py-10 sm:px-6 sm:py-16">
                if !bare && translations.len() > 1 {
                    language_tabs(translations: translations, shown: locale.clone())
                }
                if form.sent {
                    <div role="status">
                        <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">(texts.sent_title)</h1>
                        <p class="mt-4 leading-7 text-slate-600">(texts.sent)</p>
                    </div>
                    <a href=(again.as_str()) class="mt-6 inline-flex min-h-11 items-center text-sm font-semibold text-brand-700 hover:underline">(texts.another)</a>
                } else {
                    <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">(texts.title)</h1>
                    <p class="mt-4 leading-7 text-slate-600">(texts.intro)</p>
                    contact_fields(locale: &locale, texts: texts, form: &form, bare: bare)
                }
            </section>
        )
    })
}

#[component]
async fn contact_fields(
    cx: &Cx,
    locale: &Locale,
    texts: &'static Texts,
    form: &ContactForm,
    bare: bool,
) -> Result<impl View> {
    let action = _site::contact::action(cx, bare);
    let options: Vec<(&str, &str)> = std::iter::once(("", texts.choose))
        .chain(
            FeedbackCategory::ALL
                .iter()
                .zip(texts.topics)
                .map(|(category, label)| (category.as_str(), label)),
        )
        .collect();
    // The service's messages are English, so each field has its own here.
    let error = |field: &str, text: &'static str| form.errors.contains_key(field).then_some(text);
    Ok(view! {
        <form method="post" action=(action.as_str()) class="mt-8 space-y-5">
            if form.limited {
                alert(message: texts.limited, tone: Tone::Danger)
            }
            <input type="hidden" name="lang" value=(locale.as_str())>
            <div class="absolute -left-[9999px]" aria-hidden="true">
                <label>
                    "Leave this empty"
                    <input type="text" name=(TRAP_FIELD) tabindex="-1" autocomplete="off">
                </label>
            </div>
            select_field(label: texts.topic, name: "category", options: &options, value: form.category.as_str(), error: error("category", texts.topic_error), required: true)
            text_field(label: texts.email, name: "email", value: form.email.as_str(), input_type: "email", required: true, autocomplete: Some("email"), error: error("email", texts.email_error), hint: Some(texts.email_hint))
            textarea_field(label: texts.message, name: "message", value: form.message.as_str(), error: error("message", texts.message_error), rows: 7, required: true, min_chars: Some(MIN_MESSAGE_CHARS), max_chars: Some(MAX_MESSAGE_CHARS))
            captcha_field(texts: &texts.captcha, wrong: form.wrong_captcha, refresh: false)
            <button type="submit" class=(format!("w-full sm:w-auto {CTA}"))>(texts.send)</button>
        </form>
    })
}
