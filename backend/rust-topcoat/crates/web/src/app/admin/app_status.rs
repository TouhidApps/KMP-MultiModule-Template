//! `GET /app-status`: maintenance mode and the update policy per platform,
//! read by the KMP app through `GET /api/v1/app/status`.
//!
//! Each form posts with htmx and swaps only itself, showing field errors
//! inline or a "Saved" notice.

use app_core::error::{AppError, AppResult, FieldErrors};
use app_domain::app_status::{
    Maintenance, MaintenanceInput, Platform, ReleasePolicy, ReleasePolicyInput,
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{View, component, view},
};

use crate::{
    auth::signed_in,
    dashboard::{Card, DashboardPart, Group, Summary},
    http::{ResultExt, fragment, to_http},
    state::state,
    ui::{
        Tone, alert, checkbox_field, date_time, page_header, submit_button, text_field,
        textarea_field,
    },
};

crate::auth::permission_layer!(app_domain::app_status::permissions::VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "app_status",
    nav: &[crate::modules::NavEntry {
        label: "App status",
        section: crate::modules::NavSection::Administration,
        permission: Some(app_domain::app_status::permissions::VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On the dashboard ([`crate::dashboard`]).
pub const DASHBOARD: DashboardPart = DashboardPart {
    module: MODULE,
    group: Group::Health,
    load: |cx| Box::pin(summary(cx)),
};

async fn summary(cx: &Cx) -> AppResult<Summary> {
    let is_on = state(cx).app_status.maintenance().await?.enabled;
    let (value, hint) = if is_on {
        ("On", "the app shows it to every user")
    } else {
        ("Off", "the app works as usual")
    };
    Ok(Card::new("Maintenance", value, hint)
        .needs_look(is_on)
        .into())
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let maintenance = app.app_status.maintenance().await.or_http()?;
    let policies = app.app_status.release_policies().await.or_http()?;

    Ok(view! {
        page_header(
            title: "App status",
            subtitle: Some("Maintenance mode and update dialogs shown by the mobile and desktop apps."),
        )
        <div class="space-y-8">
            maintenance_form(values: MaintenanceValues::from(&maintenance), outcome: Outcome::None)
            <section>
                <h2 class="mb-3 text-lg font-semibold">"Update policy"</h2>
                <div class="grid gap-6 lg:grid-cols-2">
                    #[key(platform.as_str())]
                    for platform in Platform::ALL {
                        let saved = policies.iter().find(|policy| policy.platform == platform);
                        policy_form(platform: platform, values: PolicyValues::from_saved(saved), outcome: Outcome::None)
                    }
                </div>
            </section>
        </div>
    })
}

/// What happened on the last submit, rendered inside the form.
#[derive(Debug, Default)]
pub enum Outcome {
    #[default]
    None,
    Saved,
    Invalid(FieldErrors),
}

impl Outcome {
    fn error(&self, field: &str) -> Option<&str> {
        match self {
            Self::Invalid(fields) => fields
                .get(field)
                .and_then(|messages| messages.first())
                .map(String::as_str),
            _ => None,
        }
    }

    /// Splits a domain result: validation errors stay in the form, anything
    /// else (forbidden, internal) becomes an HTTP error.
    fn from_error(error: AppError) -> Result<Self> {
        match error {
            AppError::Validation(fields) => Ok(Self::Invalid(fields)),
            other => Err(to_http(other)),
        }
    }
}

// ---------------------------------------------------------------- maintenance

/// Raw form values, also used to re-render the form after a failed submit.
#[derive(Debug, Default, Deserialize)]
pub struct MaintenanceValues {
    #[serde(default)]
    enabled: Option<String>,
    #[serde(default)]
    message: String,
    #[serde(skip)]
    started_at: Option<String>,
}

impl From<&Maintenance> for MaintenanceValues {
    fn from(maintenance: &Maintenance) -> Self {
        Self {
            enabled: maintenance.enabled.then(|| "true".to_owned()),
            message: maintenance.message.clone().unwrap_or_default(),
            started_at: maintenance.started_at.map(date_time),
        }
    }
}

impl MaintenanceValues {
    fn is_enabled(&self) -> bool {
        self.enabled.as_deref() == Some("true")
    }

    fn to_input(&self) -> MaintenanceInput {
        MaintenanceInput {
            enabled: self.is_enabled(),
            message: Some(self.message.clone()),
        }
    }
}

#[route(POST "./maintenance")]
pub async fn save_maintenance(cx: &Cx, Form(values): Form<MaintenanceValues>) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let (values, outcome) = match state(cx)
        .app_status
        .update_maintenance(&actor, values.to_input())
        .await
    {
        Ok(saved) => (MaintenanceValues::from(&saved), Outcome::Saved),
        Err(error) => (values, Outcome::from_error(error)?),
    };
    fragment(
        cx,
        view! { maintenance_form(values: values, outcome: outcome) },
    )
    .await
}

#[component]
async fn maintenance_form(
    cx: &Cx,
    values: MaintenanceValues,
    outcome: Outcome,
) -> Result<impl View> {
    let can_write = crate::auth::can(cx, app_domain::app_status::permissions::MANAGE);
    Ok(view! {
        <form
            hx-post=(href!(save_maintenance))
            hx-swap="outerHTML"
            class="space-y-4 rounded-xl border border-slate-200 bg-white p-6 shadow-sm"
        >
            <div class="flex items-start justify-between gap-4">
                <div>
                    <h2 class="text-lg font-semibold">"Maintenance mode"</h2>
                    <p class="text-sm text-slate-500">"While on, the app shows a blocking maintenance screen."</p>
                </div>
                if values.is_enabled() {
                    alert(message: "Maintenance is ON", tone: Tone::Warning)
                }
            </div>
            if matches!(outcome, Outcome::Saved) {
                alert(message: "Saved.", tone: Tone::Success)
            }
            checkbox_field(label: "Maintenance is active", name: "enabled", checked: values.is_enabled())
            textarea_field(
                label: "Message (optional)",
                name: "message",
                value: values.message.as_str(),
                error: outcome.error("message"),
                hint: Some("Plain text, up to 300 characters. Leave empty to use the app's default text."),
            )
            if let Some(started_at) = values.started_at.as_deref() {
                <p class="text-xs text-slate-500">"Active since " (started_at)</p>
            }
            submit_button(label: "Save maintenance", disabled: !can_write)
        </form>
    })
}

// ------------------------------------------------------------- release policy

#[derive(Debug, Default, Deserialize)]
pub struct PolicyValues {
    platform: String,
    #[serde(default)]
    latest_version: String,
    #[serde(default)]
    latest_build: String,
    #[serde(default)]
    min_supported_build: String,
    #[serde(default)]
    store_url: String,
    #[serde(default)]
    soft_update_enabled: Option<String>,
    #[serde(default)]
    remind_after_hours: String,
    #[serde(default)]
    message: String,
}

impl PolicyValues {
    fn from_saved(policy: Option<&ReleasePolicy>) -> Self {
        let Some(policy) = policy else {
            return Self {
                soft_update_enabled: Some("true".into()),
                remind_after_hours: "24".into(),
                ..Self::default()
            };
        };
        Self {
            platform: policy.platform.as_str().to_owned(),
            latest_version: policy.latest_version.clone(),
            latest_build: policy.latest_build.to_string(),
            min_supported_build: policy.min_supported_build.to_string(),
            store_url: policy.store_url.clone(),
            soft_update_enabled: policy.soft_update_enabled.then(|| "true".into()),
            remind_after_hours: policy.remind_after_hours.to_string(),
            message: policy.message.clone().unwrap_or_default(),
        }
    }

    /// Parses the numeric fields; a non-number is reported on its own field.
    fn to_input(&self) -> std::result::Result<ReleasePolicyInput, AppError> {
        let mut fields = FieldErrors::new();
        let mut number = |name: &str, raw: &str| {
            raw.trim().parse::<u32>().unwrap_or_else(|_| {
                fields.insert(name.to_owned(), vec!["Enter a whole number.".to_owned()]);
                0
            })
        };
        let input = ReleasePolicyInput {
            latest_build: number("latest_build", &self.latest_build),
            min_supported_build: number("min_supported_build", &self.min_supported_build),
            remind_after_hours: number("remind_after_hours", &self.remind_after_hours),
            latest_version: self.latest_version.clone(),
            store_url: self.store_url.clone(),
            soft_update_enabled: self.soft_update_enabled.as_deref() == Some("true"),
            message: Some(self.message.clone()),
        };
        if fields.is_empty() {
            Ok(input)
        } else {
            Err(AppError::Validation(fields))
        }
    }
}

#[route(POST "./release-policy")]
pub async fn save_release_policy(cx: &Cx, Form(values): Form<PolicyValues>) -> Result<Response> {
    let platform: Platform = values.platform.parse().or_http()?;
    let actor = signed_in(cx).actor();
    let service = &state(cx).app_status;

    let result = match values.to_input() {
        Ok(input) => service.update_release_policy(&actor, platform, input).await,
        Err(error) => Err(error),
    };
    let (values, outcome) = match result {
        Ok(saved) => (PolicyValues::from_saved(Some(&saved)), Outcome::Saved),
        Err(error) => (values, Outcome::from_error(error)?),
    };
    // Boxed: the form view is large and would otherwise bloat the handler future.
    Box::pin(fragment(
        cx,
        view! { policy_form(platform: platform, values: values, outcome: outcome) },
    ))
    .await
}

#[component]
async fn policy_form(
    cx: &Cx,
    platform: Platform,
    values: PolicyValues,
    outcome: Outcome,
) -> Result<impl View> {
    let can_write = crate::auth::can(cx, app_domain::app_status::permissions::MANAGE);
    Ok(view! {
        <form
            hx-post=(href!(save_release_policy))
            hx-swap="outerHTML"
            class="space-y-4 rounded-xl border border-slate-200 bg-white p-6 shadow-sm"
        >
            <input type="hidden" name="platform" value=(platform.as_str())>
            <h3 class="font-semibold">(platform.label())</h3>
            if matches!(outcome, Outcome::Saved) {
                alert(message: "Saved.", tone: Tone::Success)
            }
            <div class="grid gap-4 sm:grid-cols-3">
                text_field(label: "Latest version", name: "latest_version", value: values.latest_version.as_str(), error: outcome.error("latest_version"), required: true)
                text_field(label: "Latest build", name: "latest_build", value: values.latest_build.as_str(), input_type: "number", error: outcome.error("latest_build"), required: true)
                text_field(label: "Min. supported build", name: "min_supported_build", value: values.min_supported_build.as_str(), input_type: "number", error: outcome.error("min_supported_build"), hint: Some("Older builds must update."), required: true)
            </div>
            text_field(label: "Store URL", name: "store_url", value: values.store_url.as_str(), input_type: "url", error: outcome.error("store_url"), required: true)
            <div class="grid gap-4 sm:grid-cols-2">
                text_field(label: "Remind again after (hours)", name: "remind_after_hours", value: values.remind_after_hours.as_str(), input_type: "number", error: outcome.error("remind_after_hours"))
                <div class="sm:pt-7">
                    checkbox_field(label: "Suggest updating (soft update)", name: "soft_update_enabled", checked: values.soft_update_enabled.as_deref() == Some("true"))
                </div>
            </div>
            textarea_field(label: "Message (optional)", name: "message", value: values.message.as_str(), error: outcome.error("message"))
            submit_button(label: "Save policy", disabled: !can_write)
        </form>
    })
}
