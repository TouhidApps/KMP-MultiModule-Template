use app_domain::{access, admins, app_status, audit, auth::Admin, shared::Permission, users};
use topcoat::{
    Result,
    context::Cx,
    router::{href, request::uri},
    view::{Child, View, class, component, view},
};

use super::{
    components::{Tone, badge},
    layout::document,
};
use crate::{app, auth::can, state::state, static_files::LOGO_URL};

/// One sidebar entry, resolved for the current request.
struct NavItem {
    label: &'static str,
    url: String,
    current: bool,
}

/// A section is current on its own page and on every page below it, e.g.
/// "Users" stays highlighted on `/admin/users/{id}`. The dashboard is the
/// parent of every admin URL, so it only matches its own page (`exact`).
fn is_current_section(path: &str, url: &str, exact: bool) -> bool {
    path == url || (!exact && path.starts_with(url) && path[url.len()..].starts_with('/'))
}

/// The sidebar. Each entry names the permission its section's layer
/// requires, so admins only see links they can open.
fn nav_items(cx: &Cx) -> Vec<NavItem> {
    let path = uri(cx).path();
    macro_rules! item {
        ($label:literal, $handler:path, $permission:expr) => {
            item!($label, $handler, $permission, false)
        };
        ($label:literal, $handler:path, $permission:expr, $exact:expr) => {{
            let permission: Option<Permission> = $permission;
            permission
                .is_none_or(|permission| can(cx, permission))
                .then(|| {
                    let url = href!($handler).resolve(cx);
                    NavItem {
                        label: $label,
                        current: is_current_section(path, &url, $exact),
                        url,
                    }
                })
        }};
    }
    [
        item!("Dashboard", app::admin::dashboard, None, true),
        item!(
            "Users",
            app::admin::users::index,
            Some(users::permissions::VIEW)
        ),
        item!(
            "Audit log",
            app::admin::audit_logs::index,
            Some(audit::permissions::VIEW)
        ),
        item!(
            "App status",
            app::admin::app_status::index,
            Some(app_status::permissions::VIEW)
        ),
        item!(
            "Admins",
            app::admin::admins::index,
            Some(admins::permissions::VIEW)
        ),
        item!(
            "Roles",
            app::admin::roles::index,
            Some(access::permissions::MANAGE)
        ),
    ]
    .into_iter()
    .flatten()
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
    let items = nav_items(cx);
    let title = items
        .iter()
        .find(|item| item.current)
        .map_or(app.site.app_name.as_str(), |item| item.label);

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
                            nav_links(items: &items, label: "Main")
                            <div class="flex items-center justify-between gap-3 border-t border-slate-200 px-3 pt-4">
                                account(admin: admin)
                                sign_out_button()
                            </div>
                        </div>
                    </details>
                </header>

                <aside class="hidden border-r border-slate-200 bg-white lg:fixed lg:inset-y-0 lg:block lg:w-60">
                    <div class="flex h-16 items-center px-5">brand()</div>
                    nav_links(items: &items, label: "Sidebar")
                </aside>

                <div class="min-w-0 flex-1 lg:pl-60">
                    <header class="hidden h-16 items-center justify-end gap-4 border-b border-slate-200 bg-white px-6 lg:flex">
                        <div class="text-right">account(admin: admin)</div>
                        sign_out_button()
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

/// The section links, stacked. Large tap targets on phones.
#[component]
async fn nav_links(cx: &Cx, items: &[NavItem], label: &str) -> Result<impl View> {
    Ok(view! {
        <nav class="flex flex-col gap-1 px-0 py-3 lg:px-3 lg:py-0" aria-label=(label)>
            for item in items {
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
            }
        </nav>
    })
}

/// Who is signed in. Long emails are cut with an ellipsis instead of
/// pushing the layout wider.
#[component]
async fn account(cx: &Cx, admin: &Admin) -> Result<impl View> {
    Ok(view! {
        <div class="min-w-0 text-sm">
            <p class="truncate font-medium">(admin.name.as_str())</p>
            <p class="truncate text-xs text-slate-500">(admin.email.as_str()) " · " (admin.role.name.as_str())</p>
        </div>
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
