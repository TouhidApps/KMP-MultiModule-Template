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

use app_core::locale::Locale;
use app_domain::{
    legal::LegalDocType,
    settings::general::{ABOUT_TEXT, COMPANY_NAME, SUPPORT_EMAIL},
};
use chrono::Datelike;
use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, component, view},
};

use super::{
    SiteTexts, consent_banner, contact_form_on, contact_path, cookies_path, faq_path, landing_path,
    layout::{Seo, document},
    legal_path, site_texts,
    theme_view::theme_switch,
};
use crate::{
    consent::{Consent, consent},
    http::ResultExt,
    state::state,
    static_files::LOGO_URL,
};

/// A footer link, 44px tall on phones.
const FOOTER_LINK: &str = "inline-flex min-h-11 items-center hover:text-slate-900 sm:min-h-8";

/// What the footer shows besides fixed links, in the page's language.
struct FooterInfo {
    app_name: String,
    home: String,
    contact: Option<String>,
    privacy: String,
    terms: String,
    cookie_settings: Option<String>,
    /// The About text from Settings, or a line built from the app's name.
    about: String,
    /// The company from Settings, or the app's name.
    owner: String,
    support_email: Option<String>,
    year: i32,
    faq: String,
    /// "The app" column.
    app_links: Vec<(&'static str, String)>,
}

impl FooterInfo {
    async fn read(
        cx: &Cx,
        locale: &Locale,
        texts: &SiteTexts,
        contact: Option<String>,
        cookie_settings: Option<String>,
    ) -> Result<Self> {
        let site = &state(cx).site;
        let settings = state(cx).settings.snapshot().await.or_http()?;
        let about = settings.localized(&ABOUT_TEXT).get(locale, &site.locales);
        let company = settings.text(&COMPANY_NAME).trim();
        let email = settings.text(&SUPPORT_EMAIL).trim();
        let home = landing_path(cx, locale);
        let faq = faq_path(cx, locale);
        Ok(Self {
            about: if about.trim().is_empty() {
                format!("{} {}", site.app_name, texts.works_everywhere)
            } else {
                about.to_owned()
            },
            owner: if company.is_empty() {
                site.app_name.clone()
            } else {
                company.to_owned()
            },
            support_email: (!email.is_empty()).then(|| email.to_owned()),
            year: chrono::Utc::now().year(),
            app_links: vec![
                (texts.features, format!("{home}#features")),
                (texts.how_it_works, format!("{home}#how-it-works")),
                (texts.download, format!("{home}#download")),
            ],
            faq,
            app_name: site.app_name.clone(),
            privacy: legal_path(cx, LegalDocType::Privacy, locale),
            terms: legal_path(cx, LegalDocType::Terms, locale),
            home,
            contact,
            cookie_settings,
        })
    }
}

/// The footer: what the app is, link columns, the owner, the year and the
/// store trademark notes.
#[component]
async fn site_footer(
    cx: &Cx,
    info: &FooterInfo,
    texts: &SiteTexts,
    back: &str,
) -> Result<impl View> {
    Ok(view! {
            <footer class="border-t border-slate-200 bg-slate-50">
                <div class="mx-auto grid max-w-6xl gap-10 px-4 py-12 sm:grid-cols-2 sm:px-6 lg:grid-cols-5">
                    <div class="min-w-0 sm:col-span-2">
                        <a href=(info.home.as_str()) class="inline-flex min-h-11 items-center gap-2">
                            <img src=(LOGO_URL) alt="" class="size-7">
                            <span class="font-semibold">(info.app_name.as_str())</span>
                        </a>
                        <p class="mt-3 max-w-sm text-sm leading-6 break-words text-slate-600">(info.about.as_str())</p>
                        <div class="mt-5 flex items-center gap-3 text-sm text-slate-600">
                            <span aria-hidden="true">(texts.theme.theme)</span>
                            theme_switch(labels: &texts.theme, back: back)
                        </div>
                    </div>
                    footer_column(title: texts.the_app, links: &info.app_links)
                    <nav aria-label=(texts.help) class="min-w-0">
                        <h2 class="text-sm font-semibold text-slate-900">(texts.help)</h2>
                        <ul class="mt-3 space-y-1 text-sm text-slate-600">
                            <li><a href=(info.faq.as_str()) class=(FOOTER_LINK)>(texts.faq)</a></li>
                            if let Some(url) = &info.contact {
                                <li><a href=(url.as_str()) class=(FOOTER_LINK)>(texts.contact_us)</a></li>
                            }
                            if let Some(email) = &info.support_email {
                                <li><a href=(format!("mailto:{email}")) class=(format!("{FOOTER_LINK} break-all"))>(email.as_str())</a></li>
                            }
                        </ul>
                    </nav>
                    <nav aria-label=(texts.legal) class="min-w-0">
                        <h2 class="text-sm font-semibold text-slate-900">(texts.legal)</h2>
                        <ul class="mt-3 space-y-1 text-sm text-slate-600">
                            <li><a href=(info.privacy.as_str()) class=(FOOTER_LINK)>(texts.privacy)</a></li>
                            <li><a href=(info.terms.as_str()) class=(FOOTER_LINK)>(texts.terms)</a></li>
                            if let Some(url) = &info.cookie_settings {
                                <li><a href=(url.as_str()) class=(FOOTER_LINK)>(texts.cookie_settings)</a></li>
                            }
                        </ul>
                    </nav>
                </div>
                <div class="border-t border-slate-200">
                    <div class="mx-auto flex max-w-6xl flex-col gap-2 px-4 py-6 text-xs leading-5 text-slate-500 sm:px-6 md:flex-row md:justify-between md:gap-6">
                        <p>(format!("© {} {}. {}", info.year, info.owner, texts.rights))</p>
                        <p>(format!("{} {}", texts.google_play_trademark, texts.app_store_trademark))</p>
                    </div>
                </div>
            </footer>
    })
}

/// A titled list of links in the footer.
#[component]
async fn footer_column(
    cx: &Cx,
    title: &str,
    links: &[(&'static str, String)],
) -> Result<impl View> {
    Ok(view! {
        <nav aria-label=(title) class="min-w-0">
            <h2 class="text-sm font-semibold text-slate-900">(title)</h2>
            <ul class="mt-3 space-y-1 text-sm text-slate-600">
                for (label, url) in links {
                    <li><a href=(url.as_str()) class=(FOOTER_LINK)>(*label)</a></li>
                }
            </ul>
        </nav>
    })
}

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
    let languages = language_choices(cx, &seo, bare);
    let footer = if bare {
        None
    } else {
        Some(FooterInfo::read(cx, &locale, texts, contact.clone(), cookie_settings).await?)
    };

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

                if let Some(info) = &footer {
                    site_footer(info: info, texts: texts, back: seo.path)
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
