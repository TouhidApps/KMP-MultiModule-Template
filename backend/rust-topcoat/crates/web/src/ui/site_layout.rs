//! The public site's frame: header, footer and the SEO document. Mobile first:
//! the phone header shows the logo and one "Get the app" button; section
//! links appear from `md` up.
//!
//! Opened from the app (`?view=app`, see `in_app_view`), the page shows
//! only its content: the app has its own navigation and a close button.

use app_core::locale::Locale;
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{Child, View, component, view},
};

use super::{
    contact_form_on,
    layout::{Seo, document},
};
use crate::{app, state::state, static_files::LOGO_URL};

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
    let app_name = state(cx).site.app_name.as_str();
    let home = href!(app::_site::home).resolve(cx);
    let contact_on = match contact_form {
        Some(on) => on,
        None => contact_form_on(cx).await?,
    };
    let contact = if bare || !contact_on {
        None
    } else {
        Some(href!(app::_site::contact::page).resolve(cx))
    };
    let mut sections = vec![
        ("Features", format!("{home}#features")),
        ("Download", format!("{home}#download")),
        ("FAQ", href!(app::_site::faq::page).resolve(cx)),
    ];
    if let Some(url) = &contact {
        sections.push(("Contact", url.clone()));
    }

    Ok(view! {
        document(title: title, seo: Some(seo), lang: lang, preview: preview, share_image: share_image, home: home_page,
            <div class="flex min-h-full flex-col bg-white">
                if let Some((text, link)) = announcement {
                    announcement_bar(text: text, link: link)
                }
                if !bare {
                    <header class="sticky top-0 z-30 border-b border-slate-200/70 bg-white/90 backdrop-blur">
                        <div class="mx-auto flex h-16 max-w-6xl items-center justify-between gap-4 px-4 sm:px-6">
                            <a href=(home.as_str()) class="flex min-h-11 items-center gap-2">
                                <img src=(LOGO_URL) alt="" class="size-8">
                                <span class="font-semibold">(app_name)</span>
                            </a>
                            <nav class="hidden items-center gap-8 text-sm font-medium text-slate-600 md:flex" aria-label="Sections">
                                for (label, url) in &sections {
                                    <a href=(url.as_str()) class="hover:text-slate-900">(*label)</a>
                                }
                            </nav>
                            <a href=(sections[1].1.as_str()) class=(CTA)>"Get the app"</a>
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
                            <nav class="flex flex-wrap gap-x-6 text-sm text-slate-600" aria-label="More">
                                if let Some(url) = &contact {
                                    <a href=(url.as_str()) class="inline-flex min-h-11 items-center hover:text-slate-900">"Contact us"</a>
                                }
                                <a href=(href!(app::_site::privacy::page)) class="inline-flex min-h-11 items-center hover:text-slate-900">"Privacy policy"</a>
                                <a href=(href!(app::_site::terms::page)) class="inline-flex min-h-11 items-center hover:text-slate-900">"Terms of service"</a>
                            </nav>
                            <p class="text-xs text-slate-500">(format!("© {app_name}. All rights reserved."))</p>
                        </div>
                    </footer>
                }
            </div>
        )
    })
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

/// Links to the same page in each language it is written in: `(language,
/// path)`, with `shown` marked as the current one.
#[component]
pub async fn language_tabs(
    cx: &Cx,
    translations: Vec<(Locale, String)>,
    shown: Locale,
) -> Result<impl View> {
    Ok(view! {
        <nav class="mb-6 flex flex-wrap gap-2 text-sm" aria-label="Languages">
            for (other, other_path) in &translations {
                if *other == shown {
                    <span class="rounded-full bg-brand-50 px-3 py-1 font-medium text-brand-700" aria-current="page">(other.native_name())</span>
                } else {
                    <a href=(other_path.as_str()) hreflang=(other.as_str()) lang=(other.as_str()) class="rounded-full px-3 py-1 text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50">(other.native_name())</a>
                }
            }
        </nav>
    })
}
