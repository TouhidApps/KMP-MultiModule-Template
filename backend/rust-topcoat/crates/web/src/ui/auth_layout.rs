//! The public account pages (sign in, email code, forgot password, register)
//! share this layout: a brand panel on large screens and the form beside it.

use topcoat::{
    Result,
    context::Cx,
    router::{href, request::uri},
    view::{Child, View, class, component, view},
};

use super::{
    components::{Tone, badge},
    layout::document,
    theme_view::{ENGLISH_THEME, theme_switch},
};
use crate::{app::auth, state::state, static_files::LOGO_URL};

/// Classes for a quiet text link, e.g. "Forgot password?".
pub const TEXT_LINK: &str = "font-medium text-brand-600 hover:text-brand-700";

/// "Welcome to ABC admin panel": the greeting on the sign-in pages.
#[must_use]
pub fn welcome(app_name: &str) -> String {
    format!("Welcome to {app_name} admin panel")
}

#[component]
pub async fn auth_page(
    cx: &Cx,
    title: &str,
    #[into] heading: String,
    #[default] subheading: Option<&str>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let app = state(cx);
    let app_name = app.site.app_name.as_str();
    let env = app.env;
    let env_tone = if env.is_prod() {
        Tone::Danger
    } else {
        Tone::Warning
    };

    Ok(view! {
        document(title: title,
            <div class="flex min-h-full">
                <aside class="theme-fixed relative hidden w-[44%] flex-col justify-between overflow-hidden bg-gradient-to-br from-brand-600 via-brand-700 to-slate-900 p-12 text-white lg:flex">
                    <div class="pointer-events-none absolute -top-24 -right-24 size-96 rounded-full bg-white/10 blur-3xl"></div>
                    <div class="pointer-events-none absolute -bottom-32 -left-16 size-96 rounded-full bg-brand-500/30 blur-3xl"></div>

                    <div class="relative flex items-center gap-3">
                        <img src=(LOGO_URL) alt="" class="size-10 rounded-lg ring-1 ring-white/30">
                        <span class="text-lg font-semibold">(app_name)</span>
                    </div>

                    <div class="relative max-w-md">
                        <h2 class="text-4xl leading-tight font-semibold tracking-tight">(welcome(app_name))</h2>
                        <p class="mt-4 text-base text-brand-100">
                            "Manage users, app releases and maintenance for your apps in one place."
                        </p>
                        <ul class="mt-8 space-y-3 text-sm text-brand-50">
                            for point in ["Live user search and moderation", "Update and maintenance alerts per platform", "A full audit log of every admin action"] {
                                <li class="flex items-center gap-3">
                                    <span class="flex size-6 items-center justify-center rounded-full bg-white/15 text-xs">"✓"</span>
                                    (point)
                                </li>
                            }
                        </ul>
                    </div>

                    <p class="relative text-xs text-brand-100/80">(format!("© {app_name}. Authorised staff only."))</p>
                </aside>

                <main class="flex flex-1 flex-col justify-center px-6 py-12 sm:px-12">
                    <div class="mx-auto w-full max-w-sm">
                        <div class="mb-8">
                            <div class="flex items-center gap-3 lg:hidden">
                                <img src=(LOGO_URL) alt="" class="size-10">
                                <span class="text-lg font-semibold">(app_name)</span>
                            </div>
                            <div class="mt-6 flex items-center gap-2 lg:mt-0">
                                <h1 class="text-2xl font-semibold tracking-tight">(heading.as_str())</h1>
                                badge(label: env.label(), tone: env_tone)
                            </div>
                            if let Some(subheading) = subheading {
                                <p class="mt-2 text-sm text-slate-500">(subheading)</p>
                            }
                        </div>
                        (child)
                        <div class="mt-10 flex justify-center">theme_switch(labels: &ENGLISH_THEME, back: uri(cx).path())</div>
                    </div>
                </main>
            </div>
        )
    })
}

/// Which sign-in method is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    Password,
    EmailCode,
}

/// The "Password | Email code" switch above the sign-in forms.
#[component]
pub async fn sign_in_tabs(cx: &Cx, active: SignInMethod) -> Result<impl View> {
    let tabs = [
        (
            SignInMethod::Password,
            "Password",
            href!(auth::login::page).resolve(cx),
        ),
        (
            SignInMethod::EmailCode,
            "Email code",
            href!(auth::email_code::page).resolve(cx),
        ),
    ];
    Ok(view! {
        <nav class="mb-6 grid grid-cols-2 gap-1 rounded-lg bg-slate-100 p-1 text-sm font-medium" aria-label="Sign-in method">
            for (method, label, url) in &tabs {
                <a
                    href=(url.as_str())
                    aria-current=((*method == active).then_some("page"))
                    class=(class!(
                        "rounded-md px-3 py-2.5 text-center sm:py-1.5",
                        "bg-white text-slate-900 shadow-sm" if *method == active else "text-slate-500 hover:text-slate-900",
                    ))
                >(label)</a>
            }
        </nav>
    })
}

/// The card that holds a form on the account pages.
pub const CARD: &str = "space-y-4 rounded-xl border border-slate-200 bg-white p-6 shadow-sm";
