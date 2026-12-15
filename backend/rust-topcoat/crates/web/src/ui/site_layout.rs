//! The public site's frame: header, footer and the SEO document. Mobile first:
//! the phone header shows the logo and one "Get the app" button; section
//! links appear from `md` up.
//!
//! Opened from the app (`?view=app`, see `in_app_view`), the page shows
//! only its content: the app has its own navigation and a close button.

use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{Child, View, component, view},
};

use super::layout::{Seo, document};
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
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let app_name = state(cx).site.app_name.as_str();
    let home = href!(app::_site::home).resolve(cx);
    let sections = [
        ("Features", format!("{home}#features")),
        ("Download", format!("{home}#download")),
        ("FAQ", format!("{home}#faq")),
    ];

    Ok(view! {
        document(title: title, seo: Some(seo), lang: lang,
            <div class="flex min-h-full flex-col bg-white">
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
                            <nav class="flex flex-wrap gap-x-6 text-sm text-slate-600" aria-label="Legal">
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
