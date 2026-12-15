//! FAQs on the website: the landing page section and `/faq`.

use app_core::locale::Locale;
use app_domain::faqs::Faq;
use serde_json::json;
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{Unescaped, View, component, view},
};

use super::{Seo, language_tabs, markdown_html, prose, site_page};
use crate::{app::_site, http::ResultExt, state::state};

/// One FAQ in the language it is shown in.
#[derive(Debug, Clone)]
pub struct ShownFaq {
    pub question: String,
    /// Markdown.
    pub answer: String,
    /// `wanted` when the FAQ is translated, else the default language: a
    /// question and its answer are never mixed.
    pub locale: Locale,
}

/// `faqs` in `wanted`, each falling back to the default language.
#[must_use]
pub fn shown_faqs(cx: &Cx, faqs: &[Faq], wanted: &Locale) -> Vec<ShownFaq> {
    let locales = &state(cx).site.locales;
    faqs.iter()
        .map(|faq| {
            let translated = faq.question.exact(wanted.as_str()).is_some()
                && faq.answer.exact(wanted.as_str()).is_some();
            let locale = if translated {
                wanted.clone()
            } else {
                locales.default_locale().clone()
            };
            ShownFaq {
                question: faq.question.get(&locale, locales).to_owned(),
                answer: faq.answer.get(&locale, locales).to_owned(),
                locale,
            }
        })
        .collect()
}

/// `/faq`, or `/bn/faq` for another language.
#[must_use]
pub fn faq_path(cx: &Cx, locale: &Locale) -> String {
    if locale == state(cx).site.locales.default_locale() {
        href!(_site::faq::page).resolve(cx)
    } else {
        _site::lang_or_slug::page_path(cx, "faq", locale)
    }
}

/// The languages at least one shown FAQ is written in, with their page.
#[must_use]
pub fn faq_translations(cx: &Cx, faqs: &[Faq]) -> Vec<(Locale, String)> {
    state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter(|locale| {
            faqs.iter()
                .any(|faq| faq.answer.exact(locale.as_str()).is_some())
        })
        .map(|locale| (locale.clone(), faq_path(cx, locale)))
        .collect()
}

/// Questions as `<details>`: they open with a tap and need no JavaScript.
#[component]
pub async fn faq_list(cx: &Cx, items: Vec<ShownFaq>) -> Result<impl View> {
    Ok(view! {
        <div class="divide-y divide-slate-200 border-y border-slate-200">
            for item in &items {
                <details class="group" lang=(item.locale.as_str())>
                    <summary class="flex min-h-14 cursor-pointer list-none items-center justify-between gap-4 py-4 font-medium [&::-webkit-details-marker]:hidden">
                        (item.question.as_str())
                        <span class="shrink-0 text-xl text-slate-400 transition group-open:rotate-45" aria-hidden="true">"+"</span>
                    </summary>
                    <div class="pb-5 text-sm">prose(source: item.answer.as_str())</div>
                </details>
            }
        </div>
    })
}

/// schema.org `FAQPage` data, so search engines know the page's questions.
/// `<`, `>` and `&` are escaped, so no text can end the `<script>`.
fn json_ld(items: &[ShownFaq]) -> String {
    let data = json!({
        "@context": "https://schema.org",
        "@type": "FAQPage",
        "mainEntity": items.iter().map(|item| json!({
            "@type": "Question",
            "name": item.question,
            "acceptedAnswer": { "@type": "Answer", "text": markdown_html(&item.answer) },
        })).collect::<Vec<_>>(),
    });
    let safe = data
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    format!("<script type=\"application/ld+json\">{safe}</script>")
}

/// `/faq` and `/bn/faq`: every active FAQ in `locale`.
#[component]
pub async fn faq_page(cx: &Cx, locale: Locale, bare: bool) -> Result<impl View> {
    let app = state(cx);
    let faqs = app.faqs.active().await.or_http()?;
    let items = shown_faqs(cx, &faqs, &locale);
    let translations = faq_translations(cx, &faqs);
    let alternates: Vec<(String, String)> = if translations.len() > 1 {
        translations
            .iter()
            .map(|(other, path)| (other.to_string(), path.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let path = faq_path(cx, &locale);
    let description = format!("Answers to common questions about {}.", app.site.app_name);
    let structured = (!items.is_empty()).then(|| Unescaped::new_unchecked(json_ld(&items)));

    Ok(view! {
        site_page(
            title: "Questions and answers",
            seo: Seo { description: &description, path: &path, alternates: &alternates },
            lang: Some(locale.as_str()),
            bare: bare,
            <article class="mx-auto max-w-3xl px-4 py-10 sm:px-6 sm:py-16">
                if !bare && translations.len() > 1 {
                    language_tabs(translations: translations, shown: locale.clone())
                }
                <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">"Questions and answers"</h1>
                if items.is_empty() {
                    <p class="mt-6 text-slate-600">"No questions yet. Check back soon."</p>
                } else {
                    <div class="mt-8">faq_list(items: items)</div>
                }
                if let Some(structured) = structured {
                    (structured)
                }
            </article>
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_ld_cannot_close_its_script_tag() {
        let items = [ShownFaq {
            question: "</script><script>alert(1)</script>".into(),
            answer: "Tom & Jerry".into(),
            locale: "en".parse().unwrap(),
        }];
        let html = json_ld(&items);
        assert_eq!(html.matches("</script>").count(), 1, "{html}");
        assert!(html.contains("\"@type\":\"FAQPage\""));
        assert!(html.contains("Tom \\u0026amp; Jerry"), "{html}");
    }
}
