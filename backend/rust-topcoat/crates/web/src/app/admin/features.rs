//! `GET /features`: feature switches declared by the modules, read by the
//! app through `GET /api/v1/app/config`.
//!
//! One card per switch. Each card posts with htmx and swaps only itself,
//! showing field errors inline or a "Saved" notice.

use app_core::error::{AppError, FieldErrors};
use app_domain::{
    app_status::Platform,
    features::{FeatureRule, FeatureRuleInput, FeatureState},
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
    http::{ResultExt, fragment, to_http},
    state::state,
    ui::{
        Tone, alert, badge, checkbox_field, date_time, empty_state, page_header, submit_button,
        text_field,
    },
};

crate::auth::permission_layer!(app_domain::features::permissions::VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "features",
    nav: &[crate::modules::NavEntry {
        label: "Feature switches",
        section: crate::modules::NavSection::Administration,
        permission: Some(app_domain::features::permissions::VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let snapshot = state(cx).features.snapshot().await.or_http()?;
    let states = snapshot.states().to_vec();

    Ok(view! {
        page_header(
            title: "Feature switches",
            subtitle: Some("Turn parts of the app on or off without a release. The app picks up a change within a minute."),
        )
        if states.is_empty() {
            empty_state(
                title: "No switches yet",
                message: "Modules declare their switches in code; see docs/features/feature-switches.md.",
            )
        } else {
            <div class="grid gap-6 xl:grid-cols-2">
                #[key(feature.key)]
                for feature in states {
                    let values = SwitchValues::from_state(&feature);
                    switch_form(feature: feature, values: values, outcome: Outcome::None)
                }
            </div>
        }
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

    fn from_error(error: AppError) -> Result<Self> {
        match error {
            AppError::Validation(fields) => Ok(Self::Invalid(fields)),
            other => Err(to_http(other)),
        }
    }
}

/// Raw form values, also used to re-render the form after a failed submit.
/// Checkboxes are sent only when ticked.
#[derive(Debug, Default, Deserialize)]
pub struct SwitchValues {
    key: String,
    #[serde(default)]
    enabled: Option<String>,
    #[serde(default)]
    platform_android: Option<String>,
    #[serde(default)]
    platform_ios: Option<String>,
    #[serde(default)]
    platform_desktop: Option<String>,
    #[serde(default)]
    platform_web: Option<String>,
    #[serde(default)]
    min_build: String,
    #[serde(default)]
    rollout_percent: String,
}

fn ticked(value: Option<&String>) -> bool {
    value.is_some_and(|value| value == "true")
}

impl SwitchValues {
    fn from_state(feature: &FeatureState) -> Self {
        let rule = &feature.rule;
        let has = |platform| {
            (rule.platforms.is_empty() || rule.platforms.contains(&platform)).then(|| "true".into())
        };
        Self {
            key: feature.key.to_owned(),
            enabled: rule.enabled.then(|| "true".into()),
            platform_android: has(Platform::Android),
            platform_ios: has(Platform::Ios),
            platform_desktop: has(Platform::Desktop),
            platform_web: has(Platform::Web),
            min_build: rule
                .min_build
                .map(|build| build.to_string())
                .unwrap_or_default(),
            rollout_percent: rule.rollout_percent.to_string(),
        }
    }

    fn platform(&self, platform: Platform) -> bool {
        ticked(match platform {
            Platform::Android => self.platform_android.as_ref(),
            Platform::Ios => self.platform_ios.as_ref(),
            Platform::Desktop => self.platform_desktop.as_ref(),
            Platform::Web => self.platform_web.as_ref(),
        })
    }

    /// Parses the numbers; a non-number is reported on its own field.
    fn to_input(&self) -> std::result::Result<FeatureRuleInput, AppError> {
        let mut fields = FieldErrors::new();
        let min_build = match self.min_build.trim() {
            "" => None,
            raw => raw.parse::<u32>().map_or_else(
                |_| {
                    fields.insert("min_build".into(), vec!["Enter a whole number.".into()]);
                    None
                },
                Some,
            ),
        };
        let rollout_percent = match self.rollout_percent.trim() {
            "" => 100,
            raw => raw.parse::<u32>().unwrap_or_else(|_| {
                fields.insert(
                    "rollout_percent".into(),
                    vec!["Enter a number from 0 to 100.".into()],
                );
                100
            }),
        };
        let platforms: Vec<Platform> = Platform::ALL
            .into_iter()
            .filter(|platform| self.platform(*platform))
            .collect();
        if platforms.is_empty() && ticked(self.enabled.as_ref()) {
            fields.insert(
                "platforms".into(),
                vec!["Choose at least one platform, or turn the switch off.".into()],
            );
        }
        if !fields.is_empty() {
            return Err(AppError::Validation(fields));
        }
        Ok(FeatureRuleInput {
            enabled: ticked(self.enabled.as_ref()),
            // Nothing ticked while off: keep "every platform" for later.
            platforms: if platforms.is_empty() {
                Platform::ALL.to_vec()
            } else {
                platforms
            },
            min_build,
            rollout_percent,
        })
    }
}

/// One line about who gets the feature, e.g. "Android, iOS · build 42+ · 25%".
fn audience(rule: &FeatureRule) -> String {
    let mut parts = Vec::new();
    if !rule.platforms.is_empty() {
        parts.push(
            rule.platforms
                .iter()
                .map(|platform| platform.label())
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if let Some(build) = rule.min_build {
        parts.push(format!("build {build} and newer"));
    }
    if rule.rollout_percent < 100 {
        parts.push(format!("{}% of installs", rule.rollout_percent));
    }
    if parts.is_empty() {
        "Everyone".into()
    } else {
        parts.join(" · ")
    }
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(values): Form<SwitchValues>) -> Result<Response> {
    let service = &state(cx).features;
    let snapshot = service.snapshot().await.or_http()?;
    let Some(current) = snapshot.state(&values.key).cloned() else {
        return Err(to_http(AppError::NotFound));
    };
    let actor = signed_in(cx).actor();

    let result = match values.to_input() {
        Ok(input) => service.update(&actor, current.key, input).await,
        Err(error) => Err(error),
    };
    let (feature, values, outcome) = match result {
        Ok(saved) => {
            let values = SwitchValues::from_state(&saved);
            (saved, values, Outcome::Saved)
        }
        Err(error) => (current, values, Outcome::from_error(error)?),
    };
    // Boxed: the form view is large and would otherwise bloat the handler future.
    Box::pin(fragment(
        cx,
        view! { switch_form(feature: feature, values: values, outcome: outcome) },
    ))
    .await
}

#[component]
async fn switch_form(
    cx: &Cx,
    feature: FeatureState,
    values: SwitchValues,
    outcome: Outcome,
) -> Result<impl View> {
    let can_write = crate::auth::can(cx, app_domain::features::permissions::MANAGE);
    let rule = &feature.rule;
    let (status, tone) = match (rule.enabled, rule.is_targeted()) {
        (false, _) => ("Off", Tone::Neutral),
        (true, false) => ("On", Tone::Success),
        (true, true) => ("On for some", Tone::Warning),
    };
    let who = if rule.enabled {
        audience(rule)
    } else {
        "Nobody".into()
    };
    let default_label = if feature.default_on {
        "Default: on"
    } else {
        "Default: off"
    };
    Ok(view! {
        <form
            hx-post=(href!(save))
            hx-swap="outerHTML"
            class="space-y-4 rounded-xl border border-slate-200 bg-white p-6 shadow-sm"
        >
            <input type="hidden" name="key" value=(feature.key)>
            <div class="flex items-start justify-between gap-4">
                <div class="min-w-0">
                    <h2 class="font-semibold">(feature.label)</h2>
                    <p class="font-mono text-xs text-slate-500">(feature.key)</p>
                </div>
                badge(label: status, tone: tone)
            </div>
            <p class="text-sm text-slate-600">(feature.help)</p>
            <p class="text-sm"><span class="text-slate-500">"Who gets it: "</span>(who)</p>
            if matches!(outcome, Outcome::Saved) {
                alert(message: "Saved. The app picks it up within a minute.", tone: Tone::Success)
            }
            checkbox_field(label: "On", name: "enabled", checked: ticked(values.enabled.as_ref()))
            <fieldset class="space-y-2">
                <legend class="text-sm font-medium text-slate-700">"Platforms"</legend>
                <div class="flex flex-wrap gap-x-5">
                    checkbox_field(label: "Android", name: "platform_android", checked: values.platform(Platform::Android))
                    checkbox_field(label: "iOS", name: "platform_ios", checked: values.platform(Platform::Ios))
                    checkbox_field(label: "Desktop", name: "platform_desktop", checked: values.platform(Platform::Desktop))
                    checkbox_field(label: "Web", name: "platform_web", checked: values.platform(Platform::Web))
                </div>
                if let Some(error) = outcome.error("platforms") {
                    <p class="text-sm text-rose-600">(error)</p>
                }
            </fieldset>
            <div class="grid gap-4 sm:grid-cols-2">
                text_field(label: "From build", name: "min_build", value: values.min_build.as_str(), input_type: "number", error: outcome.error("min_build"), hint: Some("Older builds never get it. Empty: every build."))
                text_field(label: "Rollout (% of installs)", name: "rollout_percent", value: values.rollout_percent.as_str(), input_type: "number", error: outcome.error("rollout_percent"), hint: Some("100 for everyone. Raising it keeps the installs that have it."))
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3">
                <p class="text-xs text-slate-500">
                    (default_label)
                    if let Some(at) = feature.updated_at {
                        " · changed " (date_time(at))
                    }
                </p>
                submit_button(label: "Save switch", disabled: !can_write)
            </div>
        </form>
    })
}
