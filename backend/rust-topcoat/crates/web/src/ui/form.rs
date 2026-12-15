use app_core::{
    error::FieldErrors,
    locale::{Locales, Localized},
};
use topcoat::{
    Result,
    context::Cx,
    view::{View, class, component, element_id, view},
};

const INPUT: &str = "block w-full rounded-lg border-0 px-3 py-2.5 sm:py-2 text-base sm:text-sm shadow-sm ring-1 ring-inset placeholder:text-slate-400 focus:ring-2 focus:ring-inset focus:ring-brand-600";

/// The first message for `field`, to show under its input.
#[must_use]
pub fn first_error<'a>(fields: &'a FieldErrors, field: &str) -> Option<&'a str> {
    fields
        .get(field)
        .and_then(|messages| messages.first())
        .map(String::as_str)
}

/// A labelled text input with an optional hint and error message.
#[component]
pub async fn text_field(
    cx: &Cx,
    label: &str,
    name: &str,
    #[default] value: &str,
    #[default("text")] input_type: &str,
    #[default] error: Option<&str>,
    #[default] hint: Option<&str>,
    #[default] required: bool,
    #[default] autocomplete: Option<&str>,
) -> Result<impl View> {
    let id = element_id(cx);
    let has_error = error.is_some();
    Ok(view! {
        <div>
            <label for=(&id) class="mb-1 block text-sm font-medium text-slate-700">(label)</label>
            <input
                id=(&id)
                name=(name)
                type=(input_type)
                value=(value)
                required=(required)
                autocomplete=(autocomplete)
                aria-invalid=(if has_error { "true" } else { "false" })
                class=(class!(INPUT, "ring-rose-400" if has_error else "ring-slate-300"))
            >
            if let Some(error) = error {
                <p class="mt-1 text-xs text-rose-600">(error)</p>
            } else if let Some(hint) = hint {
                <p class="mt-1 text-xs text-slate-500">(hint)</p>
            }
        </div>
    })
}

/// A labelled multi-line text input.
#[component]
pub async fn textarea_field(
    cx: &Cx,
    label: &str,
    name: &str,
    #[default] value: &str,
    #[default] error: Option<&str>,
    #[default] hint: Option<&str>,
) -> Result<impl View> {
    let id = element_id(cx);
    let has_error = error.is_some();
    Ok(view! {
        <div>
            <label for=(&id) class="mb-1 block text-sm font-medium text-slate-700">(label)</label>
            <textarea
                id=(&id)
                name=(name)
                rows="3"
                class=(class!(INPUT, "ring-rose-400" if has_error else "ring-slate-300"))
            >(value)</textarea>
            if let Some(error) = error {
                <p class="mt-1 text-xs text-rose-600">(error)</p>
            } else if let Some(hint) = hint {
                <p class="mt-1 text-xs text-slate-500">(hint)</p>
            }
        </div>
    })
}

/// One text per language, as tabs (no JavaScript: radio buttons and CSS, see
/// "localized fields" in `styles/app.css`). Each language is sent as
/// `<name>[<locale>]`; read it back with [`Localized::from_form`]. Errors are
/// looked up as `<name>[<locale>]` (one language) and `<name>` (the field).
#[component]
pub async fn localized_field(
    cx: &Cx,
    label: &str,
    name: &str,
    locales: &Locales,
    value: &Localized,
    errors: &FieldErrors,
    #[default] multiline: bool,
    #[default] required: bool,
    #[default] hint: Option<&str>,
    /// Lines of a multi-line field; 4 when not given.
    #[default]
    rows: Option<u32>,
) -> Result<impl View> {
    let id = element_id(cx);
    let rows = rows.unwrap_or(4).to_string();
    let default_name = locales.default_locale().native_name();
    let field_error = first_error(errors, name);
    let tabs: Vec<_> = locales
        .all()
        .iter()
        .map(|locale| {
            let field = Localized::field_name(name, locale);
            let error = first_error(errors, &field).map(str::to_owned);
            let text = value.exact(locale.as_str()).unwrap_or_default().to_owned();
            (locale, field, error, text)
        })
        .collect();
    // Open the first language with an error, else the default one.
    let open = tabs.iter().position(|tab| tab.2.is_some()).unwrap_or(0);

    Ok(view! {
        <fieldset class="localized">
            <legend class="mb-1 block text-sm font-medium text-slate-700">
                (label)
                if required {
                    <span class="text-rose-600" aria-hidden="true">" *"</span>
                }
            </legend>
            <div class="localized-tabs mb-2 flex flex-wrap gap-1" role="tablist">
                #[key(tab.0.as_str())]
                for (index, tab) in tabs.iter().enumerate() {
                    <label class="localized-tab inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50">
                        <input
                            type="radio"
                            class="sr-only"
                            name=(format!("{id}-tab"))
                            form="localized-tabs-only"
                            checked=(index == open)
                        >
                        (tab.0.native_name())
                        if tab.2.is_some() {
                            <span class="size-1.5 rounded-full bg-rose-500" aria-label="has an error"></span>
                        } else if tab.3.is_empty() {
                            <span class="size-1.5 rounded-full bg-slate-300" aria-label="not filled in"></span>
                        }
                    </label>
                }
            </div>
            <div class="localized-panels">
                #[key(tab.0.as_str())]
                for (index, tab) in tabs.iter().enumerate() {
                    <div lang=(tab.0.as_str())>
                        if multiline {
                            <textarea
                                id=(format!("{id}-{}", tab.0))
                                name=(tab.1.as_str())
                                rows=(rows.as_str())
                                dir=(if tab.0.is_rtl() { "rtl" } else { "auto" })
                                aria-label=(format!("{label} ({})", tab.0.native_name()))
                                placeholder=(if index == 0 { String::new() } else { format!("Empty: {default_name} is shown") })
                                class=(class!(INPUT, "ring-rose-400" if tab.2.is_some() else "ring-slate-300"))
                            >(tab.3.as_str())</textarea>
                        } else {
                            <input
                                id=(format!("{id}-{}", tab.0))
                                name=(tab.1.as_str())
                                value=(tab.3.as_str())
                                dir=(if tab.0.is_rtl() { "rtl" } else { "auto" })
                                aria-label=(format!("{label} ({})", tab.0.native_name()))
                                placeholder=(if index == 0 { String::new() } else { format!("Empty: {default_name} is shown") })
                                class=(class!(INPUT, "ring-rose-400" if tab.2.is_some() else "ring-slate-300"))
                            >
                        }
                        if let Some(error) = &tab.2 {
                            <p class="mt-1 text-xs text-rose-600">(error.as_str())</p>
                        }
                    </div>
                }
            </div>
            if let Some(error) = field_error {
                <p class="mt-1 text-xs text-rose-600">(error)</p>
            } else if let Some(hint) = hint {
                <p class="mt-1 text-xs text-slate-500">(hint)</p>
            }
        </fieldset>
    })
}

/// A labelled drop-down list. `options` are `(value, label)` pairs.
#[component]
pub async fn select_field(
    cx: &Cx,
    label: &str,
    name: &str,
    options: &[(&str, &str)],
    #[default] value: &str,
    #[default] error: Option<&str>,
    #[default] hint: Option<&str>,
) -> Result<impl View> {
    let id = element_id(cx);
    let has_error = error.is_some();
    Ok(view! {
        <div>
            <label for=(&id) class="mb-1 block text-sm font-medium text-slate-700">(label)</label>
            <select
                id=(&id)
                name=(name)
                aria-invalid=(if has_error { "true" } else { "false" })
                class=(class!(INPUT, "pr-8", "ring-rose-400" if has_error else "ring-slate-300"))
            >
                for (option_value, option_label) in options {
                    <option value=(*option_value) selected=(*option_value == value)>(*option_label)</option>
                }
            </select>
            if let Some(error) = error {
                <p class="mt-1 text-xs text-rose-600">(error)</p>
            } else if let Some(hint) = hint {
                <p class="mt-1 text-xs text-slate-500">(hint)</p>
            }
        </div>
    })
}

/// A checkbox that always submits a value: `"true"` when ticked, nothing otherwise.
#[component]
pub async fn checkbox_field(cx: &Cx, label: &str, name: &str, checked: bool) -> Result<impl View> {
    let id = element_id(cx);
    Ok(view! {
        <div class="flex min-h-11 items-center gap-3 sm:min-h-0 sm:gap-2">
            <input
                id=(&id)
                name=(name)
                type="checkbox"
                value="true"
                checked=(checked)
                class="size-5 rounded border-slate-300 sm:size-4 text-brand-600 focus:ring-brand-600"
            >
            <label for=(&id) class="text-sm text-slate-700">(label)</label>
        </div>
    })
}

/// The primary submit button, with an htmx loading spinner.
#[component]
pub async fn submit_button(
    cx: &Cx,
    label: &str,
    #[default] disabled: bool,
    #[default] full_width: bool,
) -> Result<impl View> {
    Ok(view! {
        <button
            type="submit"
            disabled=(disabled)
            class=(class!(
                "w-full justify-center" if full_width,
                "inline-flex items-center gap-2 rounded-lg bg-brand-600 px-4 py-3 sm:py-2 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-brand-600 disabled:cursor-not-allowed disabled:opacity-50",
            ))
        >
            <span class="htmx-indicator size-3 animate-spin rounded-full border-2 border-white/40 border-t-white"></span>
            (label)
        </button>
    })
}
