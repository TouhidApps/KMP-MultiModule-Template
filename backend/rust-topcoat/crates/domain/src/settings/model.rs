use std::collections::{BTreeMap, BTreeSet};

use app_core::locale::{Locale, Locales, Localized};

use crate::shared::Email;

/// The type of a setting: decides the form field, the validation and the
/// stored text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    /// On or off. Stored as `true` / `false`.
    Toggle,
    /// A whole number within `min..=max`.
    Number { min: i64, max: i64 },
    /// One line of text.
    Text { max_chars: usize },
    /// Several lines of text.
    LongText { max_chars: usize },
    /// One line matching `pattern` (a whole-text regular expression), or
    /// empty. `error` says what is expected.
    Pattern {
        pattern: &'static str,
        error: &'static str,
    },
    /// An email address, or empty.
    Email,
    /// An `https://` (or `http://`) address, or empty.
    Url,
    /// One of `options` (`value`, `label`).
    Choice {
        options: &'static [(&'static str, &'static str)],
    },
    /// Text in every offered language (`LOCALES`), each at most `max_chars`.
    /// Stored as JSON; the form shows one tab per language.
    Translated { max_chars: usize, multiline: bool },
}

/// A setting declared by a feature. Declared as a `const`, so code reads it
/// with `snapshot.text(&general::SUPPORT_EMAIL)` and never misspells a key.
#[derive(Debug, Clone, Copy)]
pub struct SettingDef {
    /// `<module>.<name>`, lower case. Never rename: values are stored by key.
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: SettingKind,
    /// The stored text used until an admin changes it. Must be valid for `kind`.
    pub default: &'static str,
    /// Sent to the app in remote config. Never mark secrets public.
    pub public: bool,
}

/// A parsed setting value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Text(String),
    Localized(Localized),
}

impl SettingValue {
    /// The text stored in the database and shown in forms.
    #[must_use]
    pub fn to_stored(&self) -> String {
        match self {
            Self::Bool(value) => value.to_string(),
            Self::Int(value) => value.to_string(),
            Self::Text(value) => value.clone(),
            Self::Localized(value) => value.to_json(),
        }
    }
}

const MAX_URL_CHARS: usize = 2000;

impl SettingDef {
    /// Parses submitted or stored text. The error is shown under the field.
    pub fn parse(&self, raw: &str) -> Result<SettingValue, String> {
        let text = raw.trim();
        match self.kind {
            SettingKind::Toggle => match text {
                "true" => Ok(SettingValue::Bool(true)),
                "false" | "" => Ok(SettingValue::Bool(false)),
                _ => Err("Choose on or off.".into()),
            },
            SettingKind::Number { min, max } => text
                .parse::<i64>()
                .ok()
                .filter(|number| (min..=max).contains(number))
                .map(SettingValue::Int)
                .ok_or_else(|| format!("Enter a whole number from {min} to {max}.")),
            SettingKind::Text { max_chars } | SettingKind::LongText { max_chars } => {
                if text.chars().count() > max_chars {
                    Err(format!("Use at most {max_chars} characters."))
                } else {
                    Ok(SettingValue::Text(text.to_owned()))
                }
            }
            SettingKind::Pattern { pattern, error } => {
                let matches = regex::Regex::new(&format!("^(?:{pattern})$"))
                    .is_ok_and(|regex| regex.is_match(text));
                if text.is_empty() || matches {
                    Ok(SettingValue::Text(text.to_owned()))
                } else {
                    Err(error.into())
                }
            }
            SettingKind::Email => {
                if text.is_empty() {
                    return Ok(SettingValue::Text(String::new()));
                }
                Email::parse(text)
                    .map(|email| SettingValue::Text(email.as_str().to_owned()))
                    .map_err(|_| "Enter a valid email address.".into())
            }
            SettingKind::Url => {
                let valid = text.is_empty()
                    || ((text.starts_with("https://") || text.starts_with("http://"))
                        && text.len() > "https://".len()
                        && text.chars().count() <= MAX_URL_CHARS
                        && !text.chars().any(char::is_whitespace));
                if valid {
                    Ok(SettingValue::Text(text.to_owned()))
                } else {
                    Err("Enter a full address that starts with https://".into())
                }
            }
            SettingKind::Choice { options } => options
                .iter()
                .find(|(value, _)| *value == text)
                .map(|(value, _)| SettingValue::Text((*value).to_owned()))
                .ok_or_else(|| "Choose an option from the list.".into()),
            SettingKind::Translated { max_chars, .. } => {
                let value = Localized::from_json(text)?;
                if value
                    .iter()
                    .any(|(_, text)| text.chars().count() > max_chars)
                {
                    return Err(format!(
                        "Use at most {max_chars} characters in each language."
                    ));
                }
                Ok(SettingValue::Localized(value))
            }
        }
    }

    /// # Panics
    ///
    /// Panics when the declared default is invalid: a programming error that
    /// the registry test catches.
    #[must_use]
    pub fn default_value(&self) -> SettingValue {
        self.parse(self.default)
            .unwrap_or_else(|error| panic!("default of `{}` is invalid: {error}", self.key))
    }
}

/// The settings of one module, shown as one form.
#[derive(Debug, Clone, Copy)]
pub struct SettingsGroup {
    pub module: &'static str,
    pub label: &'static str,
    pub settings: &'static [SettingDef],
}

/// Every declared setting, grouped by module.
#[derive(Debug, Clone)]
pub struct SettingsCatalog {
    groups: Vec<SettingsGroup>,
}

impl SettingsCatalog {
    /// # Panics
    ///
    /// Panics when two settings share a key.
    #[must_use]
    pub fn new(groups: Vec<SettingsGroup>) -> Self {
        let mut seen = BTreeSet::new();
        for def in groups.iter().flat_map(|group| group.settings) {
            assert!(
                seen.insert(def.key),
                "setting `{}` is declared twice",
                def.key
            );
        }
        Self { groups }
    }

    #[must_use]
    pub fn groups(&self) -> &[SettingsGroup] {
        &self.groups
    }

    #[must_use]
    pub fn group(&self, module: &str) -> Option<&SettingsGroup> {
        self.groups.iter().find(|group| group.module == module)
    }

    pub fn defs(&self) -> impl Iterator<Item = &'static SettingDef> + '_ {
        self.groups.iter().flat_map(|group| group.settings.iter())
    }
}

/// What the database holds: changed values only, and the version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredSettings {
    pub version: i64,
    pub values: Vec<(String, String)>,
}

/// Every setting's current value, defaults filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSnapshot {
    /// Grows on every save; `0` until the first one.
    pub version: i64,
    values: BTreeMap<&'static str, SettingValue>,
    changed: BTreeSet<&'static str>,
}

impl SettingsSnapshot {
    /// Applies stored values over the defaults. Stored values that no longer
    /// parse (the type changed) or whose setting was removed are ignored.
    #[must_use]
    pub fn build(catalog: &SettingsCatalog, stored: &StoredSettings) -> Self {
        let mut values = BTreeMap::new();
        let mut changed = BTreeSet::new();
        for def in catalog.defs() {
            let saved = stored
                .values
                .iter()
                .find(|(key, _)| key == def.key)
                .and_then(|(_, raw)| def.parse(raw).ok());
            let value = match saved {
                Some(value) => {
                    if value != def.default_value() {
                        changed.insert(def.key);
                    }
                    value
                }
                None => def.default_value(),
            };
            values.insert(def.key, value);
        }
        Self {
            version: stored.version,
            values,
            changed,
        }
    }

    /// # Panics
    ///
    /// Panics when `def` is not in the catalog the snapshot was built from:
    /// a feature read a setting it did not register.
    #[must_use]
    pub fn get(&self, def: &SettingDef) -> &SettingValue {
        self.values
            .get(def.key)
            .unwrap_or_else(|| panic!("setting `{}` is not registered", def.key))
    }

    #[must_use]
    pub fn bool(&self, def: &SettingDef) -> bool {
        matches!(self.get(def), SettingValue::Bool(true))
    }

    #[must_use]
    pub fn int(&self, def: &SettingDef) -> i64 {
        match self.get(def) {
            SettingValue::Int(value) => *value,
            _ => 0,
        }
    }

    #[must_use]
    pub fn text(&self, def: &SettingDef) -> &str {
        match self.get(def) {
            SettingValue::Text(value) => value,
            _ => "",
        }
    }

    /// A translated setting, every language.
    #[must_use]
    pub fn localized(&self, def: &SettingDef) -> &Localized {
        static EMPTY: Localized = Localized::EMPTY;
        match self.get(def) {
            SettingValue::Localized(value) => value,
            _ => &EMPTY,
        }
    }

    /// A translated setting in one language, falling back to the default.
    #[must_use]
    pub fn text_in<'a>(&'a self, def: &SettingDef, locale: &Locale, locales: &Locales) -> &'a str {
        self.localized(def).get(locale, locales)
    }

    /// Whether an admin set a value other than the default.
    #[must_use]
    pub fn is_changed(&self, def: &SettingDef) -> bool {
        self.changed.contains(def.key)
    }

    /// The settings the app may read, for remote config.
    pub fn public<'a>(
        &'a self,
        catalog: &'a SettingsCatalog,
    ) -> impl Iterator<Item = (&'static str, &'a SettingValue)> + 'a {
        catalog
            .defs()
            .filter(|def| def.public)
            .map(|def| (def.key, self.get(def)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAG: SettingDef = SettingDef {
        key: "test.flag",
        label: "Flag",
        help: "",
        kind: SettingKind::Toggle,
        default: "true",
        public: false,
    };
    const LIMIT: SettingDef = SettingDef {
        key: "test.limit",
        label: "Limit",
        help: "",
        kind: SettingKind::Number { min: 1, max: 100 },
        default: "20",
        public: true,
    };
    const SITE: SettingDef = SettingDef {
        key: "test.site",
        label: "Site",
        help: "",
        kind: SettingKind::Url,
        default: "",
        public: true,
    };

    fn catalog() -> SettingsCatalog {
        SettingsCatalog::new(vec![SettingsGroup {
            module: "test",
            label: "Test",
            settings: &[FLAG, LIMIT, SITE],
        }])
    }

    #[test]
    fn parses_each_kind_and_explains_errors() {
        assert_eq!(FLAG.parse("true"), Ok(SettingValue::Bool(true)));
        assert_eq!(FLAG.parse(""), Ok(SettingValue::Bool(false)));
        assert_eq!(LIMIT.parse(" 42 "), Ok(SettingValue::Int(42)));
        assert!(LIMIT.parse("500").unwrap_err().contains("1 to 100"));
        assert!(LIMIT.parse("ten").is_err());
        assert_eq!(SITE.parse(""), Ok(SettingValue::Text(String::new())));
        assert!(SITE.parse("javascript:alert(1)").is_err());
        assert!(SITE.parse("https://example.com/a b").is_err());
    }

    #[test]
    fn snapshot_uses_defaults_until_a_value_is_stored() {
        let stored = StoredSettings {
            version: 3,
            values: vec![
                ("test.limit".into(), "50".into()),
                ("test.flag".into(), "true".into()),
                ("test.removed".into(), "x".into()),
            ],
        };

        let snapshot = SettingsSnapshot::build(&catalog(), &stored);

        assert_eq!(snapshot.version, 3);
        assert_eq!(snapshot.int(&LIMIT), 50);
        assert!(snapshot.is_changed(&LIMIT));
        assert!(snapshot.bool(&FLAG));
        assert!(!snapshot.is_changed(&FLAG), "same as the default");
        assert_eq!(snapshot.text(&SITE), "");
    }

    #[test]
    fn invalid_stored_values_fall_back_to_the_default() {
        let stored = StoredSettings {
            version: 1,
            values: vec![("test.limit".into(), "not a number".into())],
        };

        let snapshot = SettingsSnapshot::build(&catalog(), &stored);

        assert_eq!(snapshot.int(&LIMIT), 20);
    }

    #[test]
    fn only_public_settings_are_listed_for_the_app() {
        let catalog = catalog();
        let snapshot = SettingsSnapshot::build(&catalog, &StoredSettings::default());

        let keys: Vec<_> = snapshot.public(&catalog).map(|(key, _)| key).collect();

        assert_eq!(keys, ["test.limit", "test.site"]);
    }
}
