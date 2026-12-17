//! The cookie banner and the `/cookies` page ([`crate::consent`]). No
//! JavaScript: each answer is a button of a form sent to `/consent`.

use app_core::locale::Locale;
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{View, component, view},
};

use super::{Seo, SiteTexts, has_site_texts, site_page, site_texts};
use crate::{
    app::_site,
    consent::{Consent, consent, has_chosen},
    state::state,
};

/// "Reject" and "Accept" look the same, so neither is the easy way out.
const CHOICE_BUTTON: &str = "inline-flex min-h-11 flex-1 items-center justify-center rounded-lg bg-white px-4 text-sm font-semibold text-slate-900 ring-1 ring-slate-300 hover:bg-slate-50 sm:flex-none";

/// `/cookies`, or `/bn/cookies` for another language.
#[must_use]
pub fn cookies_path(cx: &Cx, locale: &Locale) -> String {
    if locale == state(cx).site.locales.default_locale() {
        href!(_site::cookies::page).resolve(cx)
    } else {
        _site::lang_or_slug::page_path(cx, "cookies", locale)
    }
}

/// The two answers, sent to `/consent`, which brings the visitor back to
/// `back`.
#[component]
async fn choice_buttons(cx: &Cx, texts: &SiteTexts, back: &str) -> Result<impl View> {
    Ok(view! {
        <form method="post" action=(href!(_site::consent::choose)) class="flex shrink-0 gap-2">
            <input type="hidden" name="back" value=(back)>
            <button type="submit" name="choice" value="reject" class=(CHOICE_BUTTON)>(texts.reject)</button>
            <button type="submit" name="choice" value="accept" class=(CHOICE_BUTTON)>(texts.accept)</button>
        </form>
    })
}

/// A card at the bottom of the screen until the visitor answers. The space
/// under the footer keeps it from covering the end of the page.
#[component]
pub async fn consent_banner(
    cx: &Cx,
    texts: &SiteTexts,
    locale: &Locale,
    back: &str,
) -> Result<impl View> {
    let settings = cookies_path(cx, locale);
    Ok(view! {
        <div class="h-48 sm:h-28" aria-hidden="true"></div>
        <section class="fixed inset-x-0 bottom-0 z-40 p-3 sm:p-4" aria-label=(texts.cookie_settings)>
            <div class="mx-auto flex max-w-3xl flex-col gap-3 rounded-2xl bg-white p-4 shadow-lg ring-1 ring-slate-200 sm:flex-row sm:items-center sm:gap-6">
                <p class="text-sm leading-6 text-slate-700">
                    (texts.consent_question) " "
                    <a href=(settings.as_str()) class="font-medium text-brand-700 underline">(texts.cookie_settings)</a>
                </p>
                choice_buttons(texts: texts, back: back)
            </div>
        </section>
    })
}

/// Which cookies the site uses and the visitor's choice, with the buttons
/// to change it.
#[component]
pub async fn cookies_page(cx: &Cx, locale: Locale, bare: bool) -> Result<impl View> {
    let texts = site_texts(locale.as_str());
    let path = cookies_path(cx, &locale);
    let offered = state(cx).site.locales.all();
    let alternates: Vec<(String, String)> = offered
        .iter()
        .filter(|other| has_site_texts(other.as_str()))
        .map(|other| (other.to_string(), cookies_path(cx, other)))
        .collect();
    let alternates = if alternates.len() > 1 {
        alternates
    } else {
        Vec::new()
    };
    let (answer, _) = consent(cx).await?;
    let gpc = answer == Consent::Rejected && !has_chosen(cx);
    let status = match answer {
        Consent::NotNeeded => texts.cookies_only_needed,
        Consent::Ask => texts.not_chosen,
        Consent::Accepted => texts.chose_accept,
        Consent::Rejected if gpc => texts.privacy_signal,
        Consent::Rejected => texts.chose_reject,
    };
    Ok(view! {
        site_page(
            title: texts.cookies_title,
            seo: Seo { description: texts.cookies_description, path: &path, alternates: &alternates },
            lang: Some(locale.as_str()),
            bare: bare,
            <article class="mx-auto max-w-3xl px-4 py-10 sm:px-6 sm:py-16">
                <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">(texts.cookies_title)</h1>
                <p class="mt-4 leading-7 text-slate-600" role="status">(status)</p>
                <h2 class="mt-10 text-xl font-semibold">(texts.essential_title)</h2>
                <p class="mt-2 leading-7 text-slate-700">(texts.essential_text)</p>
                if answer != Consent::NotNeeded {
                    <h2 class="mt-10 text-xl font-semibold">(texts.analytics_title)</h2>
                    <p class="mt-2 leading-7 text-slate-700">(texts.analytics_text)</p>
                    <div class="mt-6">choice_buttons(texts: texts, back: path.as_str())</div>
                }
            </article>
        )
    })
}
