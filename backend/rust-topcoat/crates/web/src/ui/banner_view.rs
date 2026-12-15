//! A banner as the app shows it, for the admin preview and the list's
//! thumbnail.

use app_domain::banners::BannerLink;
use topcoat::{
    Result,
    context::Cx,
    view::{View, component, view},
};

/// "Opens app screen plans/pro", "Opens https://…", or "No link".
#[must_use]
pub fn banner_link_text(link: Option<&BannerLink>) -> String {
    match link {
        Some(BannerLink::Web(url)) => format!("Opens {url} in the in-app browser"),
        Some(BannerLink::Screen(route)) => format!("Opens the app screen {route}"),
        None => "No link".to_owned(),
    }
}

/// The image with its alt text, and what a tap does.
#[component]
pub async fn banner_card(
    cx: &Cx,
    image_url: &str,
    /// Alt text.
    title: &str,
    link_text: &str,
    /// The language of the text, for `lang`.
    lang: &str,
) -> Result<impl View> {
    Ok(view! {
        <figure class="max-w-md overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm" lang=(lang)>
            <img src=(image_url) alt=(title) loading="lazy" class="w-full bg-slate-100 object-cover">
            <figcaption class="px-4 py-3 text-sm">
                <span class="block font-medium text-slate-900">(title)</span>
                <span class="block text-xs text-slate-500">(link_text)</span>
            </figcaption>
        </figure>
    })
}

/// A small image for the admin list; empty `alt` because the title is
/// next to it.
#[component]
pub async fn banner_thumb(cx: &Cx, image_url: &str) -> Result<impl View> {
    Ok(view! {
        <img src=(image_url) alt="" loading="lazy" class="h-10 w-24 shrink-0 rounded-md bg-slate-100 object-cover ring-1 ring-slate-200">
    })
}
