//! The domain modules in this build, in one place.
//!
//! A *module* is one feature: its folder under `src/`, its tables, its admin
//! pages and its API. Each feature exposes `pub const MODULE: Module` in its
//! `mod.rs`, and [`modules`] lists them. The web crate has a matching list
//! (`app_web::modules`) for navigation; a test keeps the two in step.
//!
//! - **Add a feature:** create the folder, its `MODULE`, and add one line to
//!   [`modules`]. The order here is the order of the role editor.
//! - **Remove a feature:** delete its folders and its lines here and in
//!   `app_web::modules`, then add a migration that drops its tables.
//!
//! See `docs/guides/add-backend-module.md`.

use crate::{
    access::{self, PermissionCatalog},
    admins, app_analytics, app_errors, app_status, audit, backups, banners, devices, emails, faqs,
    features::{self, FeatureCatalog, FeatureDef},
    feedback,
    jobs::{self, JobCatalog, JobDef, ScheduleDef},
    landing, legal, login_analytics, media, notices, outgoing_calls, pages, push, rate_limits,
    server_errors,
    settings::{self, SettingDef, SettingsCatalog, SettingsGroup},
    shared::PermissionGroup,
    system_health, users, web_analytics,
};

/// One feature, as the rest of the system sees it.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    /// Stable, lower case. Every permission of the module starts with
    /// `<key>.` (`users.view`). Never rename: roles store permission keys.
    pub key: &'static str,
    pub permissions: PermissionGroup,
    /// Runtime settings, edited on `/admin/settings` under the permission
    /// group's label. Keys start with `<key>.` like permissions.
    pub settings: &'static [SettingDef],
    /// Switches that turn parts of the app on or off, edited on
    /// `/admin/features`. Keys start with `<key>.` like permissions.
    pub features: &'static [FeatureDef],
    /// Background job kinds; each needs a handler in `app_web::jobs`. Kinds
    /// start with `<key>.`.
    pub jobs: &'static [JobDef],
    /// Recurring runs of this module's jobs.
    pub schedules: &'static [ScheduleDef],
}

/// Every domain module, in role-editor order.
#[must_use]
pub fn modules() -> Vec<Module> {
    vec![
        users::MODULE,
        devices::MODULE,
        landing::MODULE,
        pages::MODULE,
        legal::MODULE,
        faqs::MODULE,
        notices::MODULE,
        banners::MODULE,
        media::MODULE,
        push::MODULE,
        emails::MODULE,
        feedback::MODULE,
        app_analytics::MODULE,
        web_analytics::MODULE,
        login_analytics::MODULE,
        app_errors::MODULE,
        server_errors::MODULE,
        outgoing_calls::MODULE,
        rate_limits::MODULE,
        system_health::MODULE,
        app_status::MODULE,
        features::MODULE,
        audit::MODULE,
        admins::MODULE,
        settings::MODULE,
        jobs::MODULE,
        backups::MODULE,
        access::MODULE,
    ]
}

/// Every module's jobs and schedules.
#[must_use]
pub fn job_catalog() -> JobCatalog {
    JobCatalog {
        jobs: modules()
            .iter()
            .flat_map(|module| module.jobs.iter().copied())
            .collect(),
        schedules: modules()
            .iter()
            .flat_map(|module| module.schedules.iter().copied())
            .collect(),
    }
}

/// Every permission of every module.
#[must_use]
pub fn permission_catalog() -> PermissionCatalog {
    PermissionCatalog::new(
        modules()
            .into_iter()
            .map(|module| module.permissions)
            .collect(),
    )
}

/// Every module's feature switches, in module order.
#[must_use]
pub fn feature_catalog() -> FeatureCatalog {
    FeatureCatalog::new(
        modules()
            .iter()
            .flat_map(|module| module.features.iter().copied())
            .collect(),
    )
}

/// Every module's settings, one group per module that declares any.
#[must_use]
pub fn settings_catalog() -> SettingsCatalog {
    SettingsCatalog::new(
        modules()
            .into_iter()
            .filter(|module| !module.settings.is_empty())
            .map(|module| SettingsGroup {
                module: module.key,
                label: if module.key == settings::MODULE.key {
                    "General"
                } else {
                    module.permissions.label
                },
                settings: module.settings,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{feature_catalog, job_catalog, modules, permission_catalog, settings_catalog};

    #[test]
    fn jobs_belong_to_their_module_and_schedules_are_valid() {
        let catalog = job_catalog();
        let mut kinds = BTreeSet::new();
        for module in modules() {
            for job in module.jobs {
                assert!(
                    job.kind.starts_with(&format!("{}.", module.key)),
                    "job `{}` is not in module `{}`",
                    job.kind,
                    module.key
                );
                assert!(kinds.insert(job.kind), "job `{}` declared twice", job.kind);
                assert!(job.max_attempts >= 1, "{}", job.kind);
            }
        }
        for schedule in &catalog.schedules {
            assert!(
                catalog.job(schedule.kind).is_some(),
                "{} has no JobDef",
                schedule.kind
            );
            assert!(
                schedule.next_after(chrono::Utc::now()).is_some(),
                "{}",
                schedule.kind
            );
        }
    }

    #[test]
    fn settings_belong_to_their_module_and_have_valid_defaults() {
        let catalog = settings_catalog();
        for module in modules() {
            for def in module.settings {
                assert!(
                    def.key.starts_with(&format!("{}.", module.key)),
                    "setting `{}` is not in module `{}`",
                    def.key,
                    module.key
                );
                assert!(
                    def.parse(def.default).is_ok(),
                    "bad default for `{}`",
                    def.key
                );
            }
        }
        assert!(catalog.group("settings").is_some());
    }

    #[test]
    fn feature_switches_belong_to_their_module_and_have_clean_keys() {
        let catalog = feature_catalog();
        for module in modules() {
            for def in module.features {
                let name = def
                    .key
                    .strip_prefix(&format!("{}.", module.key))
                    .unwrap_or_else(|| {
                        panic!("feature `{}` is not in module `{}`", def.key, module.key)
                    });
                assert!(
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                    "bad feature key `{}`",
                    def.key
                );
                assert!(!def.label.is_empty(), "`{}` needs a label", def.key);
            }
        }
        assert!(catalog.get("users.sign_up").is_some());
    }

    #[test]
    fn module_keys_are_unique() {
        let keys: Vec<_> = modules().iter().map(|module| module.key).collect();
        let unique: BTreeSet<_> = keys.iter().collect();
        assert_eq!(keys.len(), unique.len(), "duplicate module key in {keys:?}");
    }

    #[test]
    fn permissions_start_with_their_module_key() {
        for module in modules() {
            for info in module.permissions.permissions {
                let key = info.permission.key();
                let (prefix, action) = key.split_once('.').expect("<module>.<action>");
                assert_eq!(
                    prefix, module.key,
                    "`{key}` is not in module `{}`",
                    module.key
                );
                assert!(
                    !action.is_empty()
                        && action.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                    "bad permission key `{key}`"
                );
            }
        }
    }

    #[test]
    fn viewer_defaults_are_read_only() {
        let catalog = permission_catalog();
        let viewer = catalog.read_only();
        assert!(viewer.contains_key("users.view"));
        assert!(!viewer.contains_key("users.manage"));
    }
}
