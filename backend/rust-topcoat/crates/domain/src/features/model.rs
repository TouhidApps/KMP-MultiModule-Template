use std::collections::BTreeSet;

use app_core::error::{AppError, AppResult, FieldErrors};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::app_status::Platform;

/// A switch declared by a module. Declared as a `const`, so code reads it
/// with `snapshot.is_on(&SIGN_UP)` and never misspells a key.
#[derive(Debug, Clone, Copy)]
pub struct FeatureDef {
    /// `<module>.<name>`, lower case. Never rename: the app and the stored
    /// rules use it.
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    /// Whether the feature is on until an admin changes it.
    pub default_on: bool,
}

/// The highest "from build" an admin may enter (fits PostgreSQL `INTEGER`).
pub const MAX_MIN_BUILD: u32 = 2_000_000_000;

/// Who gets a feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRule {
    pub enabled: bool,
    /// Only these platforms. Empty means every platform.
    pub platforms: Vec<Platform>,
    /// Builds below this never get the feature.
    pub min_build: Option<u32>,
    /// Share of installs that get it, 0 to 100. Decided by the install id,
    /// so one install keeps its answer and raising the share only adds installs.
    pub rollout_percent: u8,
}

impl FeatureRule {
    /// The rule of a switch nobody changed: on or off for everyone.
    #[must_use]
    pub fn default_for(def: &FeatureDef) -> Self {
        Self {
            enabled: def.default_on,
            platforms: Vec::new(),
            min_build: None,
            rollout_percent: 100,
        }
    }

    /// `true` when the switch is on but not for everyone.
    #[must_use]
    pub fn is_targeted(&self) -> bool {
        self.enabled
            && (!self.platforms.is_empty()
                || self.min_build.is_some()
                || self.rollout_percent < 100)
    }

    /// The answer for one install of the app.
    #[must_use]
    pub fn is_on_for(&self, key: &str, client: &ClientInfo) -> bool {
        if !self.enabled {
            return false;
        }
        if !self.platforms.is_empty() && !self.platforms.contains(&client.platform) {
            return false;
        }
        if self.min_build.is_some_and(|min| client.build < min) {
            return false;
        }
        match (self.rollout_percent, client.installation_id) {
            (100.., _) => true,
            // A partial rollout needs the install id; without it, stay off.
            (_, None) => false,
            (percent, Some(id)) => rollout_bucket(key, id) < percent,
        }
    }
}

/// What the app tells the server about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientInfo {
    pub platform: Platform,
    pub build: u32,
    pub installation_id: Option<Uuid>,
}

/// A stable number from 0 to 99 for one install and one switch. Each
/// switch has its own order, so the same installs are not always first.
#[must_use]
pub fn rollout_bucket(key: &str, installation_id: Uuid) -> u8 {
    let digest = Sha256::new()
        .chain_update(key.as_bytes())
        .chain_update(b":")
        .chain_update(installation_id.as_bytes())
        .finalize();
    let mut first = [0_u8; 8];
    first.copy_from_slice(&digest[..8]);
    u8::try_from(u64::from_be_bytes(first) % 100).expect("below 100")
}

/// What an admin submits for one switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRuleInput {
    pub enabled: bool,
    pub platforms: Vec<Platform>,
    pub min_build: Option<u32>,
    pub rollout_percent: u32,
}

impl FeatureRuleInput {
    /// Checks the numbers; every platform selected means "all" (stored empty).
    pub fn validate(self) -> AppResult<FeatureRule> {
        let mut errors = FieldErrors::new();
        if self.rollout_percent > 100 {
            errors
                .entry("rollout_percent".into())
                .or_default()
                .push("Enter a number from 0 to 100.".into());
        }
        if self.min_build.is_some_and(|build| build > MAX_MIN_BUILD) {
            errors
                .entry("min_build".into())
                .or_default()
                .push(format!("Enter a build from 0 to {MAX_MIN_BUILD}."));
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        let chosen: BTreeSet<Platform> = self.platforms.into_iter().collect();
        let platforms = if chosen.len() == Platform::ALL.len() {
            Vec::new()
        } else {
            Platform::ALL
                .into_iter()
                .filter(|platform| chosen.contains(platform))
                .collect()
        };
        Ok(FeatureRule {
            enabled: self.enabled,
            platforms,
            min_build: self.min_build.filter(|build| *build > 0),
            rollout_percent: u8::try_from(self.rollout_percent).expect("checked above"),
        })
    }
}

/// A rule an admin saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFeature {
    pub key: String,
    pub rule: FeatureRule,
    pub updated_at: DateTime<Utc>,
}

/// Every declared switch.
#[derive(Debug, Clone)]
pub struct FeatureCatalog {
    defs: Vec<FeatureDef>,
}

impl FeatureCatalog {
    /// # Panics
    ///
    /// Panics when two switches share a key.
    #[must_use]
    pub fn new(defs: Vec<FeatureDef>) -> Self {
        let mut seen = BTreeSet::new();
        for def in &defs {
            assert!(
                seen.insert(def.key),
                "feature `{}` is declared twice",
                def.key
            );
        }
        Self { defs }
    }

    #[must_use]
    pub fn defs(&self) -> &[FeatureDef] {
        &self.defs
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&FeatureDef> {
        self.defs.iter().find(|def| def.key == key)
    }
}

/// One switch with its current rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureState {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub default_on: bool,
    pub rule: FeatureRule,
    /// `None` until an admin changes the switch.
    pub updated_at: Option<DateTime<Utc>>,
}

/// Every switch's current rule, defaults filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureSnapshot {
    states: Vec<FeatureState>,
}

impl FeatureSnapshot {
    /// Applies stored rules over the defaults. Rules of removed switches are
    /// ignored.
    #[must_use]
    pub fn build(catalog: &FeatureCatalog, stored: &[StoredFeature]) -> Self {
        let states = catalog
            .defs()
            .iter()
            .map(|def| {
                let saved = stored.iter().find(|row| row.key == def.key);
                FeatureState {
                    key: def.key,
                    label: def.label,
                    help: def.help,
                    default_on: def.default_on,
                    rule: saved
                        .map_or_else(|| FeatureRule::default_for(def), |row| row.rule.clone()),
                    updated_at: saved.map(|row| row.updated_at),
                }
            })
            .collect();
        Self { states }
    }

    #[must_use]
    pub fn states(&self) -> &[FeatureState] {
        &self.states
    }

    #[must_use]
    pub fn state(&self, key: &str) -> Option<&FeatureState> {
        self.states.iter().find(|state| state.key == key)
    }

    /// For server code: on or off, ignoring platform, build and rollout
    /// (the server does not know them for every request).
    ///
    /// # Panics
    ///
    /// Panics when `def` is not registered in any module.
    #[must_use]
    pub fn is_on(&self, def: &FeatureDef) -> bool {
        self.state(def.key)
            .unwrap_or_else(|| panic!("feature `{}` is not registered", def.key))
            .rule
            .enabled
    }

    /// Every switch's answer for one install, in catalog order.
    #[must_use]
    pub fn for_client(&self, client: &ClientInfo) -> Vec<(&'static str, bool)> {
        self.states
            .iter()
            .map(|state| (state.key, state.rule.is_on_for(state.key, client)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: FeatureDef = FeatureDef {
        key: "test.chat",
        label: "Chat",
        help: "",
        default_on: false,
    };
    const SHOP: FeatureDef = FeatureDef {
        key: "test.shop",
        label: "Shop",
        help: "",
        default_on: true,
    };

    fn client(platform: Platform, build: u32, id: Option<u128>) -> ClientInfo {
        ClientInfo {
            platform,
            build,
            installation_id: id.map(Uuid::from_u128),
        }
    }

    fn rule(enabled: bool) -> FeatureRule {
        FeatureRule {
            enabled,
            platforms: Vec::new(),
            min_build: None,
            rollout_percent: 100,
        }
    }

    #[test]
    fn defaults_apply_until_a_rule_is_stored() {
        let catalog = FeatureCatalog::new(vec![CHAT, SHOP]);
        let stored = [
            StoredFeature {
                key: "test.chat".into(),
                rule: rule(true),
                updated_at: DateTime::UNIX_EPOCH,
            },
            StoredFeature {
                key: "test.removed".into(),
                rule: rule(true),
                updated_at: DateTime::UNIX_EPOCH,
            },
        ];

        let snapshot = FeatureSnapshot::build(&catalog, &stored);

        assert!(snapshot.is_on(&CHAT));
        assert!(snapshot.is_on(&SHOP), "default on");
        assert_eq!(snapshot.states().len(), 2, "removed switches are dropped");
        assert!(snapshot.state("test.shop").unwrap().updated_at.is_none());
    }

    #[test]
    fn platforms_and_min_build_limit_who_gets_a_feature() {
        let rule = FeatureRule {
            platforms: vec![Platform::Android],
            min_build: Some(20),
            ..rule(true)
        };

        assert!(rule.is_on_for("k", &client(Platform::Android, 20, None)));
        assert!(!rule.is_on_for("k", &client(Platform::Android, 19, None)));
        assert!(!rule.is_on_for("k", &client(Platform::Ios, 99, None)));
        assert!(rule.is_targeted());
        assert!(
            !FeatureRule {
                enabled: false,
                ..rule.clone()
            }
            .is_on_for("k", &client(Platform::Android, 20, None))
        );
    }

    #[test]
    fn rollout_is_stable_per_install_and_grows_with_the_share() {
        let installs: Vec<ClientInfo> = (1..=1000)
            .map(|n| client(Platform::Ios, 1, Some(n)))
            .collect();
        let on_with = |percent: u8| -> Vec<bool> {
            let rule = FeatureRule {
                rollout_percent: percent,
                ..rule(true)
            };
            installs
                .iter()
                .map(|c| rule.is_on_for("test.chat", c))
                .collect()
        };

        let ten = on_with(10);
        let fifty = on_with(50);
        let count = |answers: &[bool]| answers.iter().filter(|on| **on).count();

        assert!(
            (50..150).contains(&count(&ten)),
            "about 10%: {}",
            count(&ten)
        );
        assert!(
            (400..600).contains(&count(&fifty)),
            "about 50%: {}",
            count(&fifty)
        );
        assert!(
            ten.iter()
                .zip(&fifty)
                .all(|(at_ten, at_fifty)| !at_ten || *at_fifty),
            "raising the share keeps everyone who had it"
        );
        assert_eq!(ten, on_with(10), "same answer every time");
        assert_eq!(count(&on_with(0)), 0);
        assert_eq!(count(&on_with(100)), 1000);
    }

    #[test]
    fn a_partial_rollout_without_an_install_id_stays_off() {
        let rule = FeatureRule {
            rollout_percent: 99,
            ..rule(true)
        };

        assert!(!rule.is_on_for("k", &client(Platform::Web, 1, None)));
    }

    #[test]
    fn input_is_checked_and_every_platform_means_all() {
        let all = FeatureRuleInput {
            enabled: true,
            platforms: Platform::ALL.to_vec(),
            min_build: Some(0),
            rollout_percent: 100,
        }
        .validate()
        .unwrap();
        let error = FeatureRuleInput {
            enabled: true,
            platforms: vec![],
            min_build: Some(MAX_MIN_BUILD + 1),
            rollout_percent: 101,
        }
        .validate()
        .unwrap_err();

        assert_eq!(all.platforms, Vec::<Platform>::new());
        assert_eq!(all.min_build, None, "0 means no limit");
        assert!(!all.is_targeted());
        let AppError::Validation(fields) = error else {
            panic!("expected a validation error");
        };
        assert!(fields.contains_key("rollout_percent"));
        assert!(fields.contains_key("min_build"));
    }
}
