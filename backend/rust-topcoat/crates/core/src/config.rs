//! Strongly typed configuration, read from environment variables and validated
//! once at startup (12-factor). The same build runs in UAT and PROD; only the
//! environment differs.

use std::{fmt, str::FromStr};

use crate::locale::Locales;

/// The deployment environment, mirroring the KMP app's UAT / PROD flavours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Uat,
    Prod,
}

impl AppEnv {
    #[must_use]
    pub fn is_prod(self) -> bool {
        self == Self::Prod
    }

    /// Short label shown in the admin UI, e.g. a "UAT" badge.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Uat => "UAT",
            Self::Prod => "PROD",
        }
    }
}

impl FromStr for AppEnv {
    type Err = ConfigError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "uat" => Ok(Self::Uat),
            "prod" | "production" => Ok(Self::Prod),
            _ => Err(ConfigError::Invalid {
                key: "APP_ENV",
                reason: "expected `uat` or `prod`".into(),
            }),
        }
    }
}

impl fmt::Display for AppEnv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// A value that must never appear in logs. `Debug` prints `<redacted>`.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the raw value. Call it only where the secret is consumed.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

/// Credentials for the first admin, created at startup when no admin exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedAdmin {
    pub email: String,
    pub password: Secret,
}

/// What the admin panel shows and where it lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteConfig {
    /// Shown on the sign-in page and in emails, e.g. "Welcome to ABC admin panel".
    pub app_name: String,
    /// Public URL without a trailing slash. Links in emails use it, never the
    /// request's `Host` header (which a client can forge).
    pub base_url: String,
    /// Whether people can request an account. New accounts still need approval.
    pub registration_enabled: bool,
    /// Languages for translated content (`LOCALES=en,bn`), default first.
    pub locales: Locales,
}

/// Outgoing email. Without `smtp_url` (UAT only) emails are written to the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailConfig {
    pub from: String,
    /// `smtps://user:password@host:465` or `smtp://user:password@host:587?tls=required`.
    pub smtp_url: Option<Secret>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub env: AppEnv,
    /// May contain a password, so it is kept as a [`Secret`].
    pub database_url: Secret,
    pub database_max_connections: u32,
    pub seed_admin: Option<SeedAdmin>,
    pub site: SiteConfig,
    pub mail: MailConfig,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("missing required environment variable `{0}`")]
    Missing(&'static str),
    #[error("invalid value for `{key}`: {reason}")]
    Invalid { key: &'static str, reason: String },
}

const MIN_SEED_PASSWORD_LEN: usize = 12;
const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_APP_NAME: &str = "KMP.BD";
const DEV_BASE_URL: &str = "http://localhost:3000";
const DEV_MAIL_FROM: &str = "no-reply@localhost";

impl Config {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Reads the configuration through `lookup`, so tests never touch the
    /// real process environment.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let required = |key: &'static str| {
            lookup(key)
                .filter(|value| !value.trim().is_empty())
                .ok_or(ConfigError::Missing(key))
        };

        let env = required("APP_ENV")?.parse()?;
        let database_url = Secret::new(required("DATABASE_URL")?);
        let database_max_connections = match lookup("DATABASE_MAX_CONNECTIONS") {
            None => DEFAULT_MAX_CONNECTIONS,
            Some(raw) => parse_positive(&raw, "DATABASE_MAX_CONNECTIONS")?,
        };
        let seed_admin = read_seed_admin(&lookup)?;
        let site = read_site(&lookup, env)?;
        let mail = read_mail(&lookup, env)?;

        Ok(Self {
            env,
            database_url,
            database_max_connections,
            seed_admin,
            site,
            mail,
        })
    }
}

fn non_empty(lookup: &impl Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    lookup(key)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// PROD must set a value; UAT falls back to a development default.
fn prod_required(
    lookup: &impl Fn(&str) -> Option<String>,
    env: AppEnv,
    key: &'static str,
    dev_default: &str,
) -> Result<String, ConfigError> {
    match non_empty(lookup, key) {
        Some(value) => Ok(value),
        None if env.is_prod() => Err(ConfigError::Missing(key)),
        None => Ok(dev_default.to_owned()),
    }
}

fn read_site(
    lookup: &impl Fn(&str) -> Option<String>,
    env: AppEnv,
) -> Result<SiteConfig, ConfigError> {
    let base_url = prod_required(lookup, env, "APP_BASE_URL", DEV_BASE_URL)?
        .trim_end_matches('/')
        .to_owned();
    let scheme_ok = if env.is_prod() {
        base_url.starts_with("https://")
    } else {
        base_url.starts_with("https://") || base_url.starts_with("http://")
    };
    if !scheme_ok {
        return Err(ConfigError::Invalid {
            key: "APP_BASE_URL",
            reason: "expected an http(s) URL (https in PROD)".into(),
        });
    }

    let registration_enabled = match non_empty(lookup, "REGISTRATION_ENABLED") {
        None => true,
        Some(raw) => parse_bool(&raw, "REGISTRATION_ENABLED")?,
    };

    let locales = match non_empty(lookup, "LOCALES") {
        None => Locales::default(),
        Some(raw) => Locales::parse(&raw).map_err(|reason| ConfigError::Invalid {
            key: "LOCALES",
            reason,
        })?,
    };

    Ok(SiteConfig {
        locales,
        app_name: non_empty(lookup, "APP_NAME").unwrap_or_else(|| DEFAULT_APP_NAME.to_owned()),
        base_url,
        registration_enabled,
    })
}

fn read_mail(
    lookup: &impl Fn(&str) -> Option<String>,
    env: AppEnv,
) -> Result<MailConfig, ConfigError> {
    let from = prod_required(lookup, env, "MAIL_FROM", DEV_MAIL_FROM)?;
    let smtp_url = non_empty(lookup, "SMTP_URL").map(Secret::new);
    if smtp_url.is_none() && env.is_prod() {
        return Err(ConfigError::Missing("SMTP_URL"));
    }
    Ok(MailConfig { from, smtp_url })
}

fn parse_bool(raw: &str, key: &'static str) -> Result<bool, ConfigError> {
    match raw.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        _ => Err(ConfigError::Invalid {
            key,
            reason: "expected true or false".into(),
        }),
    }
}

fn parse_positive(raw: &str, key: &'static str) -> Result<u32, ConfigError> {
    match raw.trim().parse::<u32>() {
        Ok(value) if value > 0 => Ok(value),
        _ => Err(ConfigError::Invalid {
            key,
            reason: "expected a positive integer".into(),
        }),
    }
}

fn read_seed_admin(
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<Option<SeedAdmin>, ConfigError> {
    let email = lookup("SEED_ADMIN_EMAIL").filter(|value| !value.trim().is_empty());
    let password = lookup("SEED_ADMIN_PASSWORD").filter(|value| !value.is_empty());

    match (email, password) {
        (None, None) => Ok(None),
        (Some(email), Some(password)) if password.chars().count() >= MIN_SEED_PASSWORD_LEN => {
            Ok(Some(SeedAdmin {
                email: email.trim().to_owned(),
                password: Secret::new(password),
            }))
        }
        (Some(_), Some(_)) => Err(ConfigError::Invalid {
            key: "SEED_ADMIN_PASSWORD",
            reason: format!("must be at least {MIN_SEED_PASSWORD_LEN} characters"),
        }),
        (Some(_), None) => Err(ConfigError::Missing("SEED_ADMIN_PASSWORD")),
        (None, Some(_)) => Err(ConfigError::Missing("SEED_ADMIN_EMAIL")),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        move |key| map.get(key).cloned()
    }

    const BASE: [(&str, &str); 2] = [
        ("APP_ENV", "uat"),
        ("DATABASE_URL", "postgres://localhost/app"),
    ];

    #[test]
    fn reads_minimal_config_with_defaults() {
        let config = Config::from_lookup(lookup(&BASE)).unwrap();

        assert_eq!(config.env, AppEnv::Uat);
        assert_eq!(config.database_url.expose(), "postgres://localhost/app");
        assert_eq!(config.database_max_connections, DEFAULT_MAX_CONNECTIONS);
        assert_eq!(config.seed_admin, None);
    }

    #[test]
    fn uat_has_development_defaults_for_site_and_mail() {
        let config = Config::from_lookup(lookup(&BASE)).unwrap();

        assert_eq!(config.site.app_name, DEFAULT_APP_NAME);
        assert_eq!(config.site.base_url, DEV_BASE_URL);
        assert!(config.site.registration_enabled);
        assert_eq!(config.mail.smtp_url, None, "UAT logs emails without SMTP");
    }

    #[test]
    fn reads_site_settings() {
        let mut pairs = BASE.to_vec();
        pairs.extend([
            ("APP_NAME", "ABC"),
            ("APP_BASE_URL", "https://admin.abc.com/"),
            ("REGISTRATION_ENABLED", "false"),
        ]);
        let site = Config::from_lookup(lookup(&pairs)).unwrap().site;

        assert_eq!(site.app_name, "ABC");
        assert_eq!(
            site.base_url, "https://admin.abc.com",
            "trailing slash removed"
        );
        assert!(!site.registration_enabled);
        assert_eq!(
            site.locales,
            crate::locale::Locales::default(),
            "en,bn by default"
        );
    }

    #[test]
    fn reads_and_checks_the_language_list() {
        let mut pairs = BASE.to_vec();
        pairs.push(("LOCALES", "bn, en, ar"));
        let site = Config::from_lookup(lookup(&pairs)).unwrap().site;
        let mut bad = BASE.to_vec();
        bad.push(("LOCALES", "en,English"));

        assert_eq!(site.locales.default_locale().as_str(), "bn");
        assert_eq!(site.locales.all().len(), 3);
        assert!(matches!(
            Config::from_lookup(lookup(&bad)),
            Err(ConfigError::Invalid { key: "LOCALES", .. })
        ));
    }

    #[test]
    fn prod_requires_https_base_url_and_smtp() {
        let prod = [("APP_ENV", "prod"), BASE[1]];
        assert_eq!(
            Config::from_lookup(lookup(&prod)),
            Err(ConfigError::Missing("APP_BASE_URL"))
        );

        let mut pairs = prod.to_vec();
        pairs.push(("APP_BASE_URL", "http://admin.abc.com"));
        assert!(matches!(
            Config::from_lookup(lookup(&pairs)),
            Err(ConfigError::Invalid {
                key: "APP_BASE_URL",
                ..
            })
        ));

        pairs.pop();
        pairs.extend([
            ("APP_BASE_URL", "https://admin.abc.com"),
            ("MAIL_FROM", "no-reply@abc.com"),
        ]);
        assert_eq!(
            Config::from_lookup(lookup(&pairs)),
            Err(ConfigError::Missing("SMTP_URL"))
        );

        pairs.push(("SMTP_URL", "smtps://user:secret@smtp.abc.com:465"));
        let config = Config::from_lookup(lookup(&pairs)).unwrap();
        assert!(
            !format!("{config:?}").contains("secret@"),
            "SMTP password is redacted"
        );
    }

    #[test]
    fn accepts_production_alias() {
        assert_eq!("production".parse::<AppEnv>(), Ok(AppEnv::Prod));
        assert_eq!(" PROD ".parse::<AppEnv>(), Ok(AppEnv::Prod));
    }

    #[test]
    fn rejects_unknown_environment() {
        let result = Config::from_lookup(lookup(&[("APP_ENV", "staging"), BASE[1]]));
        assert!(matches!(
            result,
            Err(ConfigError::Invalid { key: "APP_ENV", .. })
        ));
    }

    #[test]
    fn requires_database_url() {
        let result = Config::from_lookup(lookup(&[BASE[0]]));
        assert_eq!(result, Err(ConfigError::Missing("DATABASE_URL")));
    }

    #[test]
    fn rejects_zero_max_connections() {
        let mut pairs = BASE.to_vec();
        pairs.push(("DATABASE_MAX_CONNECTIONS", "0"));
        let result = Config::from_lookup(lookup(&pairs));
        assert!(matches!(
            result,
            Err(ConfigError::Invalid {
                key: "DATABASE_MAX_CONNECTIONS",
                ..
            })
        ));
    }

    #[test]
    fn seed_admin_needs_both_values_and_a_strong_password() {
        let mut pairs = BASE.to_vec();
        pairs.push(("SEED_ADMIN_EMAIL", "owner@example.com"));
        assert_eq!(
            Config::from_lookup(lookup(&pairs)),
            Err(ConfigError::Missing("SEED_ADMIN_PASSWORD"))
        );

        pairs.push(("SEED_ADMIN_PASSWORD", "short"));
        assert!(matches!(
            Config::from_lookup(lookup(&pairs)),
            Err(ConfigError::Invalid {
                key: "SEED_ADMIN_PASSWORD",
                ..
            })
        ));
    }

    #[test]
    fn debug_output_redacts_secrets() {
        let mut pairs = BASE.to_vec();
        pairs.push(("SEED_ADMIN_EMAIL", "owner@example.com"));
        pairs.push(("SEED_ADMIN_PASSWORD", "correct horse battery"));
        let config = Config::from_lookup(lookup(&pairs)).unwrap();

        let printed = format!("{config:?}");
        assert!(!printed.contains("battery"));
        assert!(!printed.contains("postgres://"));
    }
}
