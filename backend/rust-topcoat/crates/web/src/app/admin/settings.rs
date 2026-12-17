//! `GET /settings`: every module's runtime settings, one form per module.
//! `POST /settings/save` saves one form and returns it (htmx swaps it).
//!
//! The fields are built from the declarations (`SettingDef`), so a feature's
//! new setting appears here without UI changes. See `docs/features/settings.md`.

use app_core::{error::FieldErrors, locale::Localized};
use app_domain::settings::{
    SettingDef, SettingKind, SettingsGroup, SettingsSnapshot,
    permissions::{MANAGE, VIEW},
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};

use super::roles::field_errors;
use crate::{
    auth::{can, signed_in},
    http::{ResultExt, fragment},
    state::state,
    ui::{
        Tone, alert, badge, checkbox_field, first_error, localized_field, page_header,
        select_field, submit_button, text_field, textarea_field,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "settings",
    nav: &[crate::modules::NavEntry {
        label: "Settings",
        section: crate::modules::NavSection::Administration,
        permission: Some(VIEW),
        href: |cx| href!(index).resolve(cx),
        exact: false,
    }],
};

/// The hidden field that says which module's form was sent.
const MODULE_FIELD: &str = "_module";

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let settings = &state(cx).settings;
    let snapshot = settings.snapshot().await.or_http()?;
    let groups = settings.catalog().groups().to_vec();
    let errors = FieldErrors::new();

    Ok(view! {
        page_header(
            title: "Settings",
            subtitle: Some("Change how the app and this panel behave, without a new release."),
        )
        <div class="space-y-8">
            #[key(group.module)]
            for group in &groups {
                settings_form(group: group, snapshot: &snapshot, errors: &errors, saved: false)
            }
        </div>
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let settings = &state(cx).settings;
    let module = pairs
        .iter()
        .find(|(key, _)| key == MODULE_FIELD)
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let Some(group) = settings.catalog().group(&module).copied() else {
        return Err(topcoat::router::error::not_found().into());
    };
    let actor = signed_in(cx).actor();

    match settings.update(&actor, &module, &pairs).await {
        Ok(snapshot) => {
            let errors = FieldErrors::new();
            fragment(
                cx,
                view! { settings_form(group: &group, snapshot: &snapshot, errors: &errors, saved: true) },
            )
            .await
        }
        Err(error) => {
            let errors = field_errors(error)?;
            // Show what was typed, not the stored values.
            let snapshot = settings.snapshot().await.or_http()?;
            fragment(
                cx,
                view! { submitted_form(group: &group, snapshot: &snapshot, pairs: &pairs, errors: &errors) },
            )
            .await
        }
    }
}

/// One module's settings as a form.
#[component]
async fn settings_form(
    cx: &Cx,
    group: &SettingsGroup,
    snapshot: &SettingsSnapshot,
    errors: &FieldErrors,
    saved: bool,
) -> Result<impl View> {
    let values: Vec<(&SettingDef, String)> = group
        .settings
        .iter()
        .map(|def| (def, snapshot.get(def).to_stored()))
        .collect();
    Ok(view! {
        form_body(group: group, snapshot: snapshot, values: &values, errors: errors, saved: saved)
    })
}

/// The form again after a failed save, with the submitted text.
#[component]
async fn submitted_form(
    cx: &Cx,
    group: &SettingsGroup,
    snapshot: &SettingsSnapshot,
    pairs: &[(String, String)],
    errors: &FieldErrors,
) -> Result<impl View> {
    let values: Vec<(&SettingDef, String)> = group
        .settings
        .iter()
        .map(|def| {
            if matches!(def.kind, SettingKind::Translated { .. }) {
                let value = Localized::from_form(def.key, pairs)
                    .map_or_else(|| snapshot.get(def).to_stored(), |value| value.to_json());
                return (def, value);
            }
            let submitted = pairs.iter().find(|(key, _)| key == def.key);
            let value = match (submitted, def.kind) {
                (Some((_, value)), _) => value.clone(),
                (None, SettingKind::Toggle) => "false".to_owned(),
                (None, _) => snapshot.get(def).to_stored(),
            };
            (def, value)
        })
        .collect();
    Ok(view! {
        form_body(group: group, snapshot: snapshot, values: &values, errors: errors, saved: false)
    })
}

#[component]
async fn form_body(
    cx: &Cx,
    group: &SettingsGroup,
    snapshot: &SettingsSnapshot,
    values: &[(&SettingDef, String)],
    errors: &FieldErrors,
    saved: bool,
) -> Result<impl View> {
    let can_write = can(cx, MANAGE);
    let action = href!(save).resolve(cx);
    let anchor = format!("settings-{}", group.module);
    let has_errors = !errors.is_empty();

    Ok(view! {
        <form
            id=(anchor.as_str())
            method="post"
            action=(action.as_str())
            hx-post=(action.as_str())
            hx-swap="outerHTML"
            class="space-y-5 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6"
            data-animate=""
        >
            <input type="hidden" name=(MODULE_FIELD) value=(group.module)>
            <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 class="text-lg font-semibold">(group.label)</h2>
                <span class="text-xs text-slate-400">"Version " (snapshot.version.to_string())</span>
            </div>
            if saved {
                alert(message: "Settings saved.", tone: Tone::Success)
            }
            if has_errors {
                alert(message: "Nothing was saved. Fix the fields marked below.", tone: Tone::Danger)
            }
            <fieldset class="grid gap-5 md:grid-cols-2" disabled=(!can_write)>
                #[key(def.key)]
                for (def, value) in values {
                    setting_field(def: def, value: value.as_str(), errors: errors, changed: snapshot.is_changed(def))
                }
            </fieldset>
            if can_write {
                <div class="flex justify-end">
                    submit_button(label: "Save")
                </div>
            }
        </form>
    })
}

/// The right input for the setting's type, its help text and badges.
#[component]
async fn setting_field(
    cx: &Cx,
    def: &SettingDef,
    value: &str,
    errors: &FieldErrors,
    changed: bool,
) -> Result<impl View> {
    let error = first_error(errors, def.key);
    let wide = matches!(
        def.kind,
        SettingKind::LongText { .. } | SettingKind::Translated { .. }
    );
    let locales = state(cx).settings.locales();
    let translated = Localized::from_json(value).unwrap_or_default();
    let hint = Some(def.help).filter(|help| !help.is_empty());
    Ok(view! {
        <div class=(if wide { "md:col-span-2" } else { "" })>
            match def.kind {
                SettingKind::Toggle => {
                    checkbox_field(label: def.label, name: def.key, checked: value == "true")
                    if let Some(error) = error {
                        <p class="mt-1 text-xs text-rose-600">(error)</p>
                    } else if let Some(hint) = hint {
                        <p class="mt-1 text-xs text-slate-500">(hint)</p>
                    }
                }
                SettingKind::LongText { .. } => {
                    textarea_field(label: def.label, name: def.key, value: value, error: error, hint: hint)
                }
                SettingKind::Choice { options } => {
                    select_field(label: def.label, name: def.key, options: options, value: value, error: error, hint: hint)
                }
                SettingKind::Number { .. } => {
                    text_field(label: def.label, name: def.key, value: value, input_type: "number", error: error, hint: hint)
                }
                SettingKind::Email => {
                    text_field(label: def.label, name: def.key, value: value, input_type: "email", error: error, hint: hint)
                }
                SettingKind::Url => {
                    text_field(label: def.label, name: def.key, value: value, input_type: "url", error: error, hint: hint)
                }
                SettingKind::Text { .. } | SettingKind::Pattern { .. } => {
                    text_field(label: def.label, name: def.key, value: value, error: error, hint: hint)
                }
                SettingKind::Translated { multiline, .. } => {
                    localized_field(label: def.label, name: def.key, locales: locales, value: &translated, errors: errors, multiline: multiline, hint: hint)
                }
            }
            <div class="mt-1.5 flex flex-wrap gap-1.5">
                if def.public {
                    badge(label: "Sent to the app", tone: Tone::Info)
                }
                if changed {
                    badge(label: "Changed")
                }
            </div>
        </div>
    })
}
