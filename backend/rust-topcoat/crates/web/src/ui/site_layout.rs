//! The public site's frame: header, footer and the SEO document. Mobile first:
//! the phone header shows the logo and one "Get the app" button; section
//! links appear from `md` up.
//!
//! Opened from the app (`?view=app`, see `in_app_view`), the page shows
//! only its content: the app has its own navigation and a close button.
//!
//! The menu, the footer and their links follow the page's language
//! (`/bn` links to `/bn/faq`). A page written in more than one language
//! has a language menu in the header.

use app_domain::legal::LegalDocType;
use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, component, view},
};

use super::{
    consent_banner, contact_form_on, contact_path, cookies_path, faq_path, landing_path,
    layout::{Seo, document},
    legal_path, site_texts,
};
use crate::{
    consent::{Consent, consent},
    state::state,
    static_files::LOGO_URL,
};

/// Classes for the primary call-to-action button (44px tall on phones).
pub const CTA: &str = "inline-flex items-center justify-center rounded-lg bg-brand-600 px-5 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand-600";

/// Classes for a secondary button next to [`CTA`].
pub const SECONDARY_BUTTON: &str = "inline-flex items-center justify-center rounded-lg bg-white px-5 py-3 text-sm font-semibold text-slate-900 shadow-sm ring-1 ring-slate-300 hover:bg-slate-50";

#[component]
pub async fn site_page(
    cx: &Cx,
    title: &str,
    seo: Seo<'_>,
    /// The language of the page's text; English when not given.
    #[default]
    lang: Option<&str>,
    /// Inside the app's browser: no header, footer or download buttons.
    #[default]
    bare: bool,
    /// The bar above the menu: its text and, optionally, where it leads.
    #[default]
    announcement: Option<(&str, &str)>,
    /// Shown in the admin: links don't open.
    #[default]
    preview: bool,
    /// Whether the contact form is on, when the caller read it already;
    /// read from the settings when not given.
    #[default]
    contact_form: Option<bool>,
    /// See [`document`].
    #[default]
    share_image: Option<(&str, &str)>,
    /// The landing page: the app's name comes first in the title.
    #[default]
    home_page: bool,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let site = &state(cx).site;
    let app_name = site.app_name.as_str();
    let locale = lang
        .and_then(|code| site.locales.find(code))
        .unwrap_or(site.locales.default_locale())
        .clone();
    let texts = site_texts(locale.as_str());
    let home = landing_path(cx, &locale);
    let contact_on = match contact_form {
        Some(on) => on,
        None => contact_form_on(cx).await?,
    };
    let contact = if bare || !contact_on {
        None
    } else {
        Some(contact_path(cx, &locale))
    };
    let download = format!("{home}#download");
    let mut sections = vec![
        (texts.features, format!("{home}#features")),
        (texts.download, download.clone()),
        (texts.faq, faq_path(cx, &locale)),
    ];
    if let Some(url) = &contact {
        sections.push((texts.contact, url.clone()));
    }
    // Inside the app or the admin's preview nothing is asked or loaded.
    let (answer, analytics) = if bare || preview {
        (Consent::NotNeeded, None)
    } else {
        consent(cx).await?
    };
    let cookie_settings = (answer != Consent::NotNeeded).then(|| cookies_path(cx, &locale));
    let privacy = legal_path(cx, LegalDocType::Privacy, &locale);
    let terms = legal_path(cx, LegalDocType::Terms, &locale);
    let languages = language_choices(cx, &seo, bare);

    Ok(view! {
        document(title: title, seo: Some(seo), lang: lang, preview: preview, share_image: share_image, home: home_page, analytics_id: analytics.as_deref(),
            <div class="flex min-h-full flex-col bg-white">
                if let Some((text, link)) = announcement {
                    announcement_bar(text: text, link: link)
                }
                if !bare {
                    <header class="sticky top-0 z-30 border-b border-slate-200/70 bg-white/90 backdrop-blur">
                        <div class="mx-auto flex h-16 max-w-6xl items-center justify-between gap-3 px-4 sm:px-6">
                            <a href=(home.as_str()) class="flex min-h-11 min-w-0 items-center gap-2">
                                <img src=(LOGO_URL) alt="" class="size-8">
                                <span class="truncate font-semibold">(app_name)</span>
                            </a>
                            <nav class="hidden items-center gap-8 text-sm font-medium text-slate-600 md:flex" aria-label=(texts.sections)>
                                for (label, url) in &sections {
                                    <a href=(url.as_str()) class="hover:text-slate-900">(*label)</a>
                                }
                            </nav>
                            <div class="flex shrink-0 items-center gap-2">
                                if !languages.is_empty() {
                                    language_menu(label: texts.language, current: locale.as_str(), languages: &languages)
                                }
                                <a href=(download.as_str()) class=(CTA)>(texts.get_the_app)</a>
                            </div>
                        </div>
                    </header>
                }

                <main class="flex-1">(child)</main>

                if !bare {
                    <footer class="border-t border-slate-200 bg-slate-50">
                        <div class="mx-auto flex max-w-6xl flex-col gap-6 px-4 py-10 sm:px-6 md:flex-row md:items-center md:justify-between">
                            <div class="flex items-center gap-2">
                                <img src=(LOGO_URL) alt="" class="size-7">
                                <span class="text-sm font-semibold">(app_name)</span>
                            </div>
                            <nav class="flex flex-wrap gap-x-6 text-sm text-slate-600" aria-label=(texts.more)>
                                if let Some(url) = &contact {
                                    <a href=(url.as_str()) class="inline-flex min-h-11 items-center hover:text-slate-900">(texts.contact_us)</a>
                                }
                                <a href=(privacy.as_str()) class="inline-flex min-h-11 items-center hover:text-slate-900">(texts.privacy)</a>
                                <a href=(terms.as_str()) class="inline-flex min-h-11 items-center hover:text-slate-900">(texts.terms)</a>
                                if let Some(url) = &cookie_settings {
                                    <a href=(url.as_str()) class="inline-flex min-h-11 items-center hover:text-slate-900">(texts.cookie_settings)</a>
                                }
                            </nav>
                            <p class="text-xs text-slate-500">(format!("© {app_name}. {}", texts.rights))</p>
                        </div>
                    </footer>
                }
                if answer == Consent::Ask {
                    consent_banner(texts: texts, locale: &locale, back: seo.path)
                }
            </div>
        )
    })
}

/// The same page in each language it is written in: `(code, path, name)`.
/// A `<details>` menu, so it opens with a tap and needs no JavaScript; the
/// language shown is marked, not linked.
#[component]
async fn language_menu(
    cx: &Cx,
    label: &str,
    current: &str,
    languages: &[(String, String, String)],
) -> Result<impl View> {
    let current_name = languages
        .iter()
        .find(|(code, _, _)| code == current)
        .map_or(current, |(_, _, name)| name.as_str());
    Ok(view! {
        <nav class="relative" aria-label=(label)>
            <details class="group">
                <summary class="flex min-h-11 cursor-pointer list-none items-center gap-1 rounded-lg px-2.5 text-sm font-medium text-slate-700 ring-1 ring-slate-200 hover:bg-slate-50 [&::-webkit-details-marker]:hidden">
                    <span class="sr-only">(label) ": "</span>
                    <span lang=(current)>(current_name)</span>
                    <span class="text-sm text-slate-500 transition group-open:rotate-180" aria-hidden="true">"▾"</span>
                </summary>
                <ul class="absolute end-0 z-40 mt-2 min-w-36 rounded-xl bg-white p-1 text-sm shadow-lg ring-1 ring-slate-200">
                    for (code, path, name) in languages {
                        <li>
                            if code == current {
                                <span aria-current="true" lang=(code.as_str()) class="flex min-h-11 items-center rounded-lg bg-brand-50 px-3 font-medium text-brand-700">(name.as_str())</span>
                            } else {
                                <a href=(path.as_str()) hreflang=(code.as_str()) lang=(code.as_str()) class="flex min-h-11 items-center rounded-lg px-3 text-slate-700 hover:bg-slate-50">(name.as_str())</a>
                            }
                        </li>
                    }
                </ul>
            </details>
        </nav>
    })
}

/// `(code, path, name)` of each language the page is written in. Only
/// pages in more than one language get the menu, and never inside the app.
fn language_choices(cx: &Cx, seo: &Seo<'_>, bare: bool) -> Vec<(String, String, String)> {
    let site = &state(cx).site;
    if bare || seo.alternates.len() < 2 {
        Vec::new()
    } else {
        seo.alternates
            .iter()
            .map(|(code, path)| {
                let name = site
                    .locales
                    .find(code)
                    .map_or(code.as_str(), |known| known.native_name());
                (code.clone(), path.clone(), name.to_owned())
            })
            .collect()
    }
}

/// One line of news above the menu; the whole bar is the link, if any.
#[component]
async fn announcement_bar(cx: &Cx, text: &str, link: &str) -> Result<impl View> {
    Ok(view! {
        <div id="announcement" class="bg-brand-700 text-sm font-medium text-white">
            if link.is_empty() {
                <p class="px-4 py-3 text-center">(text)</p>
            } else {
                <a href=(link) class="flex min-h-11 items-center justify-center px-4 py-2.5 text-center hover:bg-brand-800">
                    <span>(text) <span aria-hidden="true">" →"</span></span>
                </a>
            }
        </div>
    })
}

/// A readable column of text for legal and other long pages.
#[component]
pub async fn article(
    cx: &Cx,
    title: &str,
    updated: &str,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let is_prod = state(cx).env.is_prod();
    Ok(view! {
        <article class="mx-auto max-w-3xl px-4 py-10 sm:px-6 sm:py-16">
            <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">(title)</h1>
            <p class="mt-2 text-sm text-slate-500">(updated)</p>
            if !is_prod {
                <p class="mt-6 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
                    "Template text, shown in UAT only. Have it reviewed and replace it before going live."
                </p>
            }
            <div class="mt-8 space-y-6 text-base leading-7 text-slate-700 [&_h2]:mt-10 [&_h2]:text-xl [&_h2]:font-semibold [&_h2]:text-slate-900">
                (child)
            </div>
        </article>
    })
}
