use app_domain::auth::Admin;
use topcoat::{
    Result,
    context::Cx,
    router::{href, request::uri},
    view::{Child, View, class, component, view},
};

use super::theme_view::{ENGLISH_THEME, theme_switch};
use super::{
    components::{Tone, badge},
    layout::document,
};
use crate::{
    app,
    auth::can,
    modules::{NavSection, modules},
    state::state,
    static_files::LOGO_URL,
};

/// One sidebar entry, resolved for the current request.
struct NavItem {
    label: &'static str,
    url: String,
    current: bool,
}

/// A section is current on its own page and on every page below it, e.g.
/// "Users" stays highlighted on `/admin/users/{id}`. The dashboard is the
/// parent of every admin URL, so it only matches its own page (`exact`).
/// Titles of signed-in pages that are not in the sidebar.
fn unlisted_page_title(cx: &Cx) -> Option<&'static str> {
    let profile = href!(app::admin::profile::index).resolve(cx);
    is_current_section(uri(cx).path(), &profile, false).then_some("My profile")
}

fn is_current_section(path: &str, url: &str, exact: bool) -> bool {
    path == url || (!exact && path.starts_with(url) && path[url.len()..].starts_with('/'))
}

/// Sidebar links the signed-in admin may open, from the module registry,
/// grouped by section in [`NavSection::ALL`] order. Empty sections are left out.
fn nav_sections(cx: &Cx) -> Vec<(NavSection, Vec<NavItem>)> {
    let path = uri(cx).path();
    let entries: Vec<_> = modules()
        .into_iter()
        .flat_map(|module| module.nav.iter().copied())
        .filter(|entry| {
            entry
                .permission
                .is_none_or(|permission| can(cx, permission))
        })
        .collect();
    NavSection::ALL
        .into_iter()
        .map(|section| {
            let items = entries
                .iter()
                .filter(|entry| entry.section == section)
                .map(|entry| {
                    let url = (entry.href)(cx);
                    NavItem {
                        label: entry.label,
                        current: is_current_section(path, &url, entry.exact),
                        url,
                    }
                })
                .collect::<Vec<_>>();
            (section, items)
        })
        .filter(|(_, items)| !items.is_empty())
        .collect()
}

/// The signed-in layout.
///
/// - Desktop (`lg`, 1024px and up): a fixed sidebar and a top bar with the
///   signed-in admin and "Sign out".
/// - Phones and tablets: one sticky top bar with a menu button. The menu is a
///   `<details>` element, so it opens without any JavaScript.
#[component]
pub async fn admin_shell(cx: &Cx, admin: &Admin, #[default] child: Child<'_>) -> Result<impl View> {
    let app = state(cx);
    let sections = nav_sections(cx);
    // Where the theme switch comes back to: this page.
    let back = uri(cx).path_and_query().map_or_else(
        || uri(cx).path().to_owned(),
        |path| path.as_str().to_owned(),
    );
    let title = sections
        .iter()
        .flat_map(|(_, items)| items)
        .find(|item| item.current)
        .map(|item| item.label)
        .or_else(|| unlisted_page_title(cx))
        .unwrap_or(app.site.app_name.as_str());

    Ok(view! {
        document(title: title,
            <div class="min-h-full lg:flex">
                <header class="sticky top-0 z-30 border-b border-slate-200 bg-white lg:hidden">
                    <details class="group" data-mobile-menu="">
                        <summary class="flex h-14 cursor-pointer list-none items-center justify-between px-4 [&::-webkit-details-marker]:hidden">
                            brand()
                            <span class="inline-flex items-center gap-2 rounded-lg px-3 py-3 text-sm font-medium text-slate-700 ring-1 ring-slate-300">
                                <span class="group-open:hidden" aria-hidden="true">"☰"</span>
                                <span class="hidden group-open:inline" aria-hidden="true">"✕"</span>
                                "Menu"
                            </span>
                        </summary>
                        <div class="max-h-[calc(100dvh-3.5rem)] overflow-y-auto border-t border-slate-200 px-3 pb-4">
                            nav_links(sections: &sections, label: "Main")
                            <div class="flex items-center justify-between gap-3 border-t border-slate-200 px-3 pt-4">
                                account(admin: admin)
                                sign_out_button()
                            </div>
                            <div class="px-3 pt-4">theme_switch(labels: &ENGLISH_THEME, back: back.as_str())</div>
                        </div>
                    </details>
                </header>

                // The logo stays put; the menu under it scrolls when it is taller than the window.
                // htmx keeps this element between pages (hx-preserve), so it is never redrawn;
                // assets/js/admin.js moves the highlight to the new page's item.
                <aside id="admin-sidebar" hx-preserve="true" class="hidden border-r border-slate-200 bg-white lg:fixed lg:inset-y-0 lg:flex lg:flex-col lg:w-60">
                    <div class="flex h-16 shrink-0 items-center px-5">brand()</div>
                    <div data-sidebar-scroll="" class="min-h-0 flex-1 overflow-y-auto overscroll-contain pb-6">
                        nav_links(sections: &sections, label: "Sidebar")
                    </div>
                </aside>

                <div class="min-w-0 flex-1 lg:pl-60">
                    <header class="hidden h-16 items-center justify-end border-b border-slate-200 bg-white px-6 lg:flex">
                        account_menu(admin: admin, back: back.as_str())
                    </header>
                    <main class="mx-auto max-w-6xl px-4 py-6 sm:px-6 lg:py-8">(child)</main>
                </div>
            </div>
        )
    })
}

/// Logo, app name and the environment badge.
#[component]
async fn brand(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let tone = if app.env.is_prod() {
        Tone::Danger
    } else {
        Tone::Warning
    };
    Ok(view! {
        <span class="flex items-center gap-2">
            <img src=(LOGO_URL) alt="" class="size-8">
            <span class="font-semibold">(app.site.app_name.as_str())</span>
            badge(label: app.env.label(), tone: tone)
        </span>
    })
}

/// The menu: the dashboard link, then one main item per section (People,
/// Content, ...) that opens to show its pages. Native `<details>`, so it works
/// without JavaScript and from the keyboard. The section of the current page
/// starts open; `assets/js/admin.js` keeps the groups the admin opened open
/// while they move between pages. Large tap targets on phones.
#[component]
async fn nav_links(
    cx: &Cx,
    sections: &[(NavSection, Vec<NavItem>)],
    label: &str,
) -> Result<impl View> {
    Ok(view! {
        <nav class="flex flex-col gap-1 px-0 py-3 lg:px-3 lg:py-0" aria-label=(label)>
            for (section, items) in sections {
                if let Some(heading) = section.heading() {
                    <details
                        data-nav-section=(section.key())
                        open=(items.iter().any(|item| item.current).then_some(""))
                        class="group"
                    >
                        <summary class=(class!(
                            "flex cursor-pointer list-none items-center justify-between rounded-lg px-3 py-3 text-sm font-semibold select-none lg:py-2",
                            "hover:bg-slate-100 [&::-webkit-details-marker]:hidden",
                            "text-brand-700" if items.iter().any(|item| item.current) else "text-slate-700",
                        ))>
                            (heading)
                            <span aria-hidden="true" class="text-xs text-slate-400 transition-transform group-open:rotate-90">"›"</span>
                        </summary>
                        <div class="mt-1 mb-2 ml-3 flex flex-col gap-1 border-l border-slate-200 pl-2">
                            for item in items {
                                nav_link(item: item)
                            }
                        </div>
                    </details>
                } else {
                    for item in items {
                        nav_link(item: item)
                    }
                }
            }
        </nav>
    })
}

/// One page link in the menu.
#[component]
async fn nav_link(cx: &Cx, item: &NavItem) -> Result<impl View> {
    Ok(view! {
        <a
            href=(item.url.as_str())
            aria-current=(item.current.then_some("page"))
            class=(class!(
                "rounded-lg px-3 py-3 text-sm font-medium lg:py-2",
                "bg-brand-50 text-brand-700" if item.current else "text-slate-600 hover:bg-slate-100 hover:text-slate-900",
            ))
        >
            (item.label)
        </a>
    })
}

/// Who is signed in, linking to their profile. Long emails are cut with an ellipsis instead of
/// pushing the layout wider.
#[component]
async fn account(cx: &Cx, admin: &Admin) -> Result<impl View> {
    Ok(view! {
        <a href=(href!(app::admin::profile::index)) title="My profile" class="block min-w-0 rounded-lg text-sm hover:text-brand-700">
            <p class="truncate font-medium">(admin.name.as_str())</p>
            <p class="truncate text-xs text-slate-500">(admin.email.as_str()) " · " (admin.role.name.as_str())</p>
        </a>
    })
}

/// The top-right account menu: a button with the admin's initial and name
/// that opens a panel with who is signed in, My profile, the theme switch and
/// Sign out. Native `<details>`; `assets/js/admin.js` closes it on a click
/// outside or Escape.
#[component]
async fn account_menu(cx: &Cx, admin: &Admin, back: &str) -> Result<impl View> {
    let initial: String = admin
        .name
        .chars()
        .next()
        .map_or_else(|| "?".to_owned(), |c| c.to_uppercase().collect());
    Ok(view! {
        <details data-account-menu="" class="group relative">
            <summary
                aria-label="Account menu"
                class="flex cursor-pointer list-none items-center gap-2 rounded-lg py-1.5 pr-2 pl-1.5 text-sm font-medium text-slate-700 select-none hover:bg-slate-100 [&::-webkit-details-marker]:hidden"
            >
                <span aria-hidden="true" class="flex size-8 items-center justify-center rounded-full bg-brand-600 text-sm font-semibold text-white">(initial)</span>
                <span class="max-w-40 truncate">(admin.name.as_str())</span>
                <span aria-hidden="true" class="text-xs text-slate-400 transition-transform group-open:rotate-180">"▾"</span>
            </summary>
            <div
                aria-label="Account"
                class="absolute right-0 z-40 mt-2 w-72 rounded-xl bg-white p-2 shadow-lg ring-1 ring-slate-200"
            >
                <div class="border-b border-slate-200 px-3 pt-2 pb-3">
                    <p class="truncate text-sm font-semibold text-slate-900">(admin.name.as_str())</p>
                    <p class="truncate text-xs text-slate-500">(admin.email.as_str())</p>
                    <p class="truncate text-xs text-slate-500">(admin.role.name.as_str())</p>
                </div>
                <a
                    href=(href!(app::admin::profile::index))
                    class="mt-2 block rounded-lg px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-100"
                >
                    "My profile"
                </a>
                <div class="flex items-center justify-between gap-3 rounded-lg px-3 py-2">
                    <span class="text-sm font-medium text-slate-700">(ENGLISH_THEME.theme)</span>
                    theme_switch(labels: &ENGLISH_THEME, back: back)
                </div>
                <form method="post" action=(href!(app::auth::logout::sign_out)) class="border-t border-slate-200 pt-2">
                    <button
                        type="submit"
                        class="w-full rounded-lg px-3 py-2 text-left text-sm font-medium text-rose-600 hover:bg-rose-50"
                    >
                        "Sign out"
                    </button>
                </form>
            </div>
        </details>
    })
}

#[component]
async fn sign_out_button(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        <form method="post" action=(href!(app::auth::logout::sign_out)) class="shrink-0">
            <button type="submit" class="rounded-lg px-3 py-3 text-sm font-medium text-slate-600 ring-1 ring-slate-300 hover:bg-slate-50 lg:py-1.5">
                "Sign out"
            </button>
        </form>
    })
}

#[cfg(test)]
mod tests {
    use super::is_current_section;

    #[test]
    fn sections_match_their_own_page_and_sub_pages() {
        assert!(is_current_section("/admin/users", "/admin/users", false));
        assert!(is_current_section("/admin/users/42", "/admin/users", false));
        assert!(!is_current_section(
            "/admin/users-archive",
            "/admin/users",
            false
        ));
        assert!(is_current_section("/admin", "/admin", true));
        assert!(!is_current_section("/admin/users", "/admin", true));
    }
}
