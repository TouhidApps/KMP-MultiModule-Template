//! The System / Light / Dark switch ([`crate::theme`]): in the admin header
//! and phone menu, the website's footer and the sign-in pages.

use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{View, class, component, view},
};

use crate::{
    app::_site,
    theme::{Theme, current},
};

/// The switch's words in one language.
#[derive(Debug)]
pub struct ThemeLabels {
    /// The group's name, read by screen readers.
    pub theme: &'static str,
    pub system: &'static str,
    pub light: &'static str,
    pub dark: &'static str,
}

/// The admin panel's words.
pub const ENGLISH_THEME: ThemeLabels = ThemeLabels {
    theme: "Theme",
    system: "System",
    light: "Light",
    dark: "Dark",
};

impl ThemeLabels {
    fn label(&self, theme: Theme) -> &'static str {
        match theme {
            Theme::System => self.system,
            Theme::Light => self.light,
            Theme::Dark => self.dark,
        }
    }
}

fn icon(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "◐",
        Theme::Light => "☀",
        Theme::Dark => "☾",
    }
}

/// Three buttons; the current choice is pressed. Sent without htmx, so the
/// page loads again with the new `<html data-theme>`, then comes back to
/// `back`.
#[component]
pub async fn theme_switch(cx: &Cx, labels: &ThemeLabels, back: &str) -> Result<impl View> {
    let chosen = current(cx);
    Ok(view! {
        <form method="post" action=(href!(_site::theme::choose)) hx-boost="false" class="inline-flex">
            <input type="hidden" name="back" value=(back)>
            <div role="group" aria-label=(labels.theme) class="inline-flex rounded-lg bg-slate-100 p-0.5 ring-1 ring-slate-200">
                for theme in Theme::ALL {
                    <button
                        type="submit"
                        name="theme"
                        value=(theme.as_str()) aria-pressed=(if theme == chosen { "true" } else { "false" })
                        title=(labels.label(theme))
                        class=(class!(
                            "inline-flex size-11 items-center justify-center rounded-md text-base leading-none sm:size-8 sm:text-sm",
                            "bg-white text-slate-900 shadow-sm ring-1 ring-slate-200" if theme == chosen else "text-slate-500 hover:text-slate-900",
                        ))
                    >
                        <span aria-hidden="true">(icon(theme))</span>
                        <span class="sr-only">(labels.label(theme))</span>
                    </button>
                }
            </div>
        </form>
    })
}
