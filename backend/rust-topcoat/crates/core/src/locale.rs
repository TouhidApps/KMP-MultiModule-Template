//! Languages and translated text.
//!
//! - [`Locale`]: a language code such as `en`, `bn` or `pt-BR`.
//! - [`Locales`]: the languages this deployment offers, from `LOCALES`
//!   (`en,bn`). The first one is the default and the fallback.
//! - [`Localized`]: one text per language, stored as `jsonb`
//!   (`{"en": "Hello", "bn": "হ্যালো"}`). Reading falls back to the default
//!   language, so a missing translation never shows an empty screen.
//!
//! See `docs/features/translations.md`.

use std::{collections::BTreeMap, fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// A language code: two or three lower-case letters, optionally followed by
/// `-` and a two-letter upper-case region (`pt-BR`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Locale(String);

impl Locale {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The language's own name, for language pickers and form tabs.
    #[must_use]
    pub fn native_name(&self) -> &str {
        match self.0.as_str() {
            "en" => "English",
            "bn" => "বাংলা",
            "ar" => "العربية",
            "hi" => "हिन्दी",
            "ur" => "اردو",
            "es" => "Español",
            "fr" => "Français",
            "de" => "Deutsch",
            "pt" | "pt-BR" => "Português",
            "id" => "Bahasa Indonesia",
            "ms" => "Bahasa Melayu",
            "tr" => "Türkçe",
            "zh" => "中文",
            "ja" => "日本語",
            other => other,
        }
    }

    /// Right-to-left scripts, for the `dir` attribute of inputs and pages.
    #[must_use]
    pub fn is_rtl(&self) -> bool {
        matches!(self.0.as_str(), "ar" | "ur" | "fa" | "he")
    }
}

impl FromStr for Locale {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let (language, region) = match raw.split_once('-') {
            Some((language, region)) => (language, Some(region)),
            None => (raw, None),
        };
        let language_ok =
            (2..=3).contains(&language.len()) && language.chars().all(|c| c.is_ascii_lowercase());
        let region_ok =
            region.is_none_or(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_uppercase()));
        if language_ok && region_ok {
            Ok(Self(raw.to_owned()))
        } else {
            Err(format!(
                "`{raw}` is not a language code like en, bn or pt-BR"
            ))
        }
    }
}

impl TryFrom<String> for Locale {
    type Error = String;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        raw.parse()
    }
}

impl From<Locale> for String {
    fn from(locale: Locale) -> Self {
        locale.0
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The languages offered, default first. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locales(Vec<Locale>);

impl Locales {
    /// Parses a comma-separated list (`en,bn`). The first is the default.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let mut locales: Vec<Locale> = Vec::new();
        for part in raw
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            let locale: Locale = part.parse()?;
            if locales.contains(&locale) {
                return Err(format!("`{locale}` is listed twice"));
            }
            locales.push(locale);
        }
        if locales.is_empty() {
            return Err("list at least one language".into());
        }
        Ok(Self(locales))
    }

    /// The fallback language.
    #[must_use]
    pub fn default_locale(&self) -> &Locale {
        &self.0[0]
    }

    #[must_use]
    pub fn all(&self) -> &[Locale] {
        &self.0
    }

    #[must_use]
    pub fn find(&self, code: &str) -> Option<&Locale> {
        self.0.iter().find(|locale| locale.as_str() == code)
    }

    /// The best offered language for an `Accept-Language` header or an app's
    /// language setting: an exact match, then the same language without the
    /// region (`bn-BD` → `bn`), then the default.
    #[must_use]
    pub fn negotiate(&self, wanted: &str) -> &Locale {
        let preferences = wanted
            .split(',')
            .map(|part| part.split(';').next().unwrap_or_default().trim());
        for preference in preferences {
            if let Some(locale) = self.find(preference) {
                return locale;
            }
            let language = preference.split(['-', '_']).next().unwrap_or_default();
            if let Some(locale) = self.find(&language.to_ascii_lowercase()) {
                return locale;
            }
        }
        self.default_locale()
    }
}

impl Default for Locales {
    /// English and Bangla, as the template's app ships both.
    fn default() -> Self {
        Self::parse("en,bn").expect("valid default")
    }
}

/// One text per language. Empty translations are not stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Localized(BTreeMap<String, String>);

/// Why a translated field was rejected. `locale` is `None` for the field as a
/// whole (the default language is missing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalizedError {
    pub locale: Option<String>,
    pub message: String,
}

impl Localized {
    /// No text in any language.
    pub const EMPTY: Self = Self(BTreeMap::new());

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets one language; empty text removes it.
    #[must_use]
    pub fn with(mut self, locale: &str, text: &str) -> Self {
        self.set(locale, text);
        self
    }

    pub fn set(&mut self, locale: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            self.0.remove(locale);
        } else {
            self.0.insert(locale.to_owned(), text.to_owned());
        }
    }

    /// The text in exactly this language, if translated.
    #[must_use]
    pub fn exact(&self, locale: &str) -> Option<&str> {
        self.0.get(locale).map(String::as_str)
    }

    /// The text in `locale`, else in the default language, else in any
    /// language, else empty.
    #[must_use]
    pub fn get<'a>(&'a self, locale: &Locale, locales: &Locales) -> &'a str {
        self.exact(locale.as_str())
            .or_else(|| self.exact(locales.default_locale().as_str()))
            .or_else(|| self.0.values().next().map(String::as_str))
            .unwrap_or_default()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(locale, text)| (locale.as_str(), text.as_str()))
    }

    /// Keeps only offered languages and checks each text. With `required`, the
    /// default language must be filled in.
    pub fn validate(
        self,
        locales: &Locales,
        required: bool,
        max_chars: usize,
    ) -> Result<Self, Vec<LocalizedError>> {
        let mut errors = Vec::new();
        let kept: BTreeMap<String, String> = self
            .0
            .into_iter()
            .filter(|(locale, _)| locales.find(locale).is_some())
            .collect();
        for (locale, text) in &kept {
            if text.chars().count() > max_chars {
                errors.push(LocalizedError {
                    locale: Some(locale.clone()),
                    message: format!("Use at most {max_chars} characters."),
                });
            }
        }
        let default = locales.default_locale();
        if required && !kept.contains_key(default.as_str()) {
            errors.push(LocalizedError {
                locale: Some(default.to_string()),
                message: format!("Enter the {} text.", default.native_name()),
            });
        }
        if errors.is_empty() {
            Ok(Self(kept))
        } else {
            Err(errors)
        }
    }

    /// The JSON stored in the database and in text settings.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.0).expect("a string map always serializes")
    }

    /// Reads [`Self::to_json`]. Empty text is an empty value.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        if raw.trim().is_empty() {
            return Ok(Self::new());
        }
        let map: BTreeMap<String, String> =
            serde_json::from_str(raw).map_err(|_| "not a translated text".to_owned())?;
        let mut localized = Self::new();
        for (locale, text) in &map {
            localized.set(locale, text);
        }
        Ok(localized)
    }

    /// Collects form fields named `<name>[<locale>]`, as rendered by the
    /// admin's `localized_field`.
    #[must_use]
    pub fn from_form(name: &str, pairs: &[(String, String)]) -> Option<Self> {
        let mut found = false;
        let mut localized = Self::new();
        for (key, value) in pairs {
            if let Some(locale) = key
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('['))
                .and_then(|rest| rest.strip_suffix(']'))
            {
                found = true;
                localized.set(locale, value);
            }
        }
        found.then_some(localized)
    }

    /// The form field name for one language.
    #[must_use]
    pub fn field_name(name: &str, locale: &Locale) -> String {
        format!("{name}[{locale}]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn en_bn() -> Locales {
        Locales::parse("en, bn").unwrap()
    }

    #[test]
    fn locale_codes_are_checked() {
        for good in ["en", "bn", "fil", "pt-BR"] {
            assert!(good.parse::<Locale>().is_ok(), "{good}");
        }
        for bad in ["", "E", "english", "EN", "pt-br", "pt_BR", "en-"] {
            assert!(bad.parse::<Locale>().is_err(), "{bad}");
        }
    }

    #[test]
    fn the_first_locale_is_the_default_and_duplicates_are_refused() {
        let locales = en_bn();

        assert_eq!(locales.default_locale().as_str(), "en");
        assert_eq!(locales.all().len(), 2);
        assert!(Locales::parse("en,en").is_err());
        assert!(Locales::parse(" , ").is_err());
    }

    #[test]
    fn negotiation_prefers_exact_then_language_then_default() {
        let locales = en_bn();

        assert_eq!(locales.negotiate("bn").as_str(), "bn");
        assert_eq!(locales.negotiate("bn-BD,en;q=0.8").as_str(), "bn");
        assert_eq!(locales.negotiate("fr-FR,fr;q=0.9").as_str(), "en");
        assert_eq!(locales.negotiate("").as_str(), "en");
    }

    #[test]
    fn reading_falls_back_to_the_default_language() {
        let locales = en_bn();
        let bn = locales.find("bn").unwrap();
        let text = Localized::new().with("en", "Hello");

        assert_eq!(text.get(bn, &locales), "Hello");
        assert_eq!(text.clone().with("bn", "হ্যালো").get(bn, &locales), "হ্যালো");
        assert_eq!(Localized::new().get(bn, &locales), "");
    }

    #[test]
    fn validation_drops_unknown_languages_and_needs_the_default_when_required() {
        let locales = en_bn();
        let only_bn = Localized::new().with("bn", "হ্যালো").with("fr", "Bonjour");

        let errors = only_bn.clone().validate(&locales, true, 100).unwrap_err();
        let optional = only_bn.validate(&locales, false, 100).unwrap();
        let too_long = Localized::new()
            .with("en", "abcdef")
            .validate(&locales, false, 3);

        assert_eq!(errors[0].locale.as_deref(), Some("en"));
        assert_eq!(optional.exact("fr"), None);
        assert_eq!(optional.exact("bn"), Some("হ্যালো"));
        assert_eq!(too_long.unwrap_err()[0].locale.as_deref(), Some("en"));
    }

    #[test]
    fn json_and_form_round_trip() {
        let text = Localized::new().with("en", " Hi ").with("bn", "");
        let pairs = vec![
            ("about[en]".to_owned(), "Hi".to_owned()),
            ("about[bn]".to_owned(), "  ".to_owned()),
            ("other".to_owned(), "x".to_owned()),
        ];

        assert_eq!(text.to_json(), r#"{"en":"Hi"}"#);
        assert_eq!(Localized::from_json(&text.to_json()).unwrap(), text);
        assert_eq!(Localized::from_json("").unwrap(), Localized::new());
        assert!(Localized::from_json("plain text").is_err());
        assert_eq!(Localized::from_form("about", &pairs), Some(text));
        assert_eq!(Localized::from_form("missing", &pairs), None);
    }
}
