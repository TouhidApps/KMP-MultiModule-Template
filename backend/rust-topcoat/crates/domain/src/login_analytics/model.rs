use std::str::FromStr;

use app_core::{
    error::AppError,
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::shared::{Email, sha256};

/// Who signs in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Audience {
    #[default]
    App,
    Admin,
}

impl Audience {
    pub const ALL: [Self; 2] = [Self::App, Self::Admin];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Admin => "admin",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::App => "App users",
            Self::Admin => "Admins",
        }
    }
}

impl FromStr for Audience {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|audience| audience.as_str() == value)
            .ok_or_else(|| AppError::field("who", "Choose app users or admins."))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// A new app account with a password.
    Register,
    Password,
    EmailCode,
    Google,
    Apple,
    /// An admin's second step: an authenticator or recovery code.
    TwoStep,
}

impl Method {
    pub const ALL: [Self; 6] = [
        Self::Register,
        Self::Password,
        Self::EmailCode,
        Self::Google,
        Self::Apple,
        Self::TwoStep,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::Password => "password",
            Self::EmailCode => "email_code",
            Self::Google => "google",
            Self::Apple => "apple",
            Self::TwoStep => "two_step",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Register => "Sign-up with password",
            Self::Password => "Password",
            Self::EmailCode => "Emailed code",
            Self::Google => "Google",
            Self::Apple => "Apple",
            Self::TwoStep => "Two-step code",
        }
    }
}

impl FromStr for Method {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|method| method.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown sign-in method `{value}`")))
    }
}

/// How a try ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    SignedIn,
    /// Signed in for the first time, with a new account.
    AccountCreated,
    /// A code was asked for; the next try says whether it was used.
    CodeSent,
    /// The password or emailed code was right; a two-step code must follow.
    NeedsTwoStep,
    /// The captcha on the form was not solved, so nothing else was checked.
    WrongCaptcha,
    /// A wrong password or code, an unknown email, or a refused token.
    WrongDetails,
    /// The form was not filled in right, or the email has an account already.
    NotAccepted,
    /// The right details of a suspended, disabled or unapproved account.
    Blocked,
    TooManyTries,
    /// New accounts are turned off.
    SignUpClosed,
    /// Our fault: the database or a service was away.
    ServerError,
}

impl Outcome {
    pub const ALL: [Self; 11] = [
        Self::SignedIn,
        Self::AccountCreated,
        Self::CodeSent,
        Self::NeedsTwoStep,
        Self::WrongCaptcha,
        Self::WrongDetails,
        Self::NotAccepted,
        Self::Blocked,
        Self::TooManyTries,
        Self::SignUpClosed,
        Self::ServerError,
    ];

    /// What an error of a sign-in service means here.
    #[must_use]
    pub fn of_error(error: &AppError) -> Self {
        match error {
            AppError::Unauthorized => Self::WrongDetails,
            AppError::Validation(_) => Self::NotAccepted,
            AppError::Forbidden => Self::Blocked,
            AppError::RateLimited => Self::TooManyTries,
            // The only conflict signing in has.
            AppError::Conflict(_) => Self::SignUpClosed,
            _ => Self::ServerError,
        }
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignedIn => "signed_in",
            Self::AccountCreated => "account_created",
            Self::CodeSent => "code_sent",
            Self::NeedsTwoStep => "needs_two_step",
            Self::WrongCaptcha => "wrong_captcha",
            Self::WrongDetails => "wrong_details",
            Self::NotAccepted => "not_accepted",
            Self::Blocked => "blocked",
            Self::TooManyTries => "too_many_tries",
            Self::SignUpClosed => "sign_up_closed",
            Self::ServerError => "server_error",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::SignedIn => "Signed in",
            Self::AccountCreated => "Account created",
            Self::CodeSent => "Code sent",
            Self::NeedsTwoStep => "Two-step code asked",
            Self::WrongCaptcha => "Captcha not solved",
            Self::WrongDetails => "Wrong details",
            Self::NotAccepted => "Form not accepted",
            Self::Blocked => "Account blocked",
            Self::TooManyTries => "Too many tries",
            Self::SignUpClosed => "Sign-up closed",
            Self::ServerError => "Server error",
        }
    }

    #[must_use]
    pub fn is_success(self) -> bool {
        matches!(self, Self::SignedIn | Self::AccountCreated)
    }

    #[must_use]
    pub fn is_failure(self) -> bool {
        !self.is_success() && !matches!(self, Self::CodeSent | Self::NeedsTwoStep)
    }
}

impl FromStr for Outcome {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|outcome| outcome.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown sign-in outcome `{value}`")))
    }
}

/// The kind of device, as far as its `User-Agent` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Android,
    Iphone,
    Ipad,
    Windows,
    Mac,
    Linux,
    Other,
}

impl Device {
    pub const ALL: [Self; 7] = [
        Self::Android,
        Self::Iphone,
        Self::Ipad,
        Self::Windows,
        Self::Mac,
        Self::Linux,
        Self::Other,
    ];

    #[must_use]
    pub fn of(user_agent: &str) -> Self {
        let agent = user_agent.to_lowercase();
        // In order: Android also says Linux, and an iPhone says Mac OS X.
        [
            ("android", Self::Android),
            ("iphone", Self::Iphone),
            ("ipad", Self::Ipad),
            ("windows", Self::Windows),
            ("mac os", Self::Mac),
            ("macos", Self::Mac),
            ("linux", Self::Linux),
        ]
        .into_iter()
        .find(|(word, _)| agent.contains(word))
        .map_or(Self::Other, |(_, device)| device)
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Iphone => "iphone",
            Self::Ipad => "ipad",
            Self::Windows => "windows",
            Self::Mac => "mac",
            Self::Linux => "linux",
            Self::Other => "other",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Android => "Android",
            Self::Iphone => "iPhone",
            Self::Ipad => "iPad",
            Self::Windows => "Windows",
            Self::Mac => "Mac",
            Self::Linux => "Linux",
            Self::Other => "Other",
        }
    }
}

impl FromStr for Device {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|device| device.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown device `{value}`")))
    }
}

/// A try to sign in, as the web layer saw it.
#[derive(Debug, Clone)]
pub struct NewAttempt<'a> {
    pub audience: Audience,
    pub method: Method,
    pub outcome: Outcome,
    /// As typed. Dropped when it is not an email address: people also type
    /// their password there.
    pub email: Option<&'a str>,
    pub ip: Option<String>,
    pub user_agent: Option<&'a str>,
}

/// A stored try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub audience: Audience,
    pub method: Method,
    pub outcome: Outcome,
    pub email_hash: Option<[u8; 32]>,
    /// `a***@example.com`.
    pub email_hint: Option<String>,
    /// The app user with that email at the time.
    pub user_id: Option<Uuid>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub device: Device,
}

impl Keyed for Attempt {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.at,
            id: self.id,
        }
    }
}

/// The same for the same address, so tries can be found and counted per
/// person without storing it. Someone with the database could still check
/// whether a given address is in it.
#[must_use]
pub fn email_fingerprint(email: &Email) -> [u8; 32] {
    sha256(&["login_analytics", email.as_str()])
}

pub(super) fn email_hint(email: &Email) -> String {
    let (local, domain) = email.as_str().split_once('@').unwrap_or_default();
    let first = local.chars().next().unwrap_or('*');
    format!("{first}***@{domain}")
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ResultFilter {
    #[default]
    All,
    SignedIn,
    Failed,
}

impl ResultFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::SignedIn, Self::Failed];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "",
            Self::SignedIn => "signed_in",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All tries",
            Self::SignedIn => "Signed in",
            Self::Failed => "Failed",
        }
    }

    #[must_use]
    pub fn shows(self, outcome: Outcome) -> bool {
        match self {
            Self::All => true,
            Self::SignedIn => outcome.is_success(),
            Self::Failed => outcome.is_failure(),
        }
    }

    /// The outcomes it shows.
    pub fn outcomes(self) -> impl Iterator<Item = Outcome> {
        Outcome::ALL
            .into_iter()
            .filter(move |outcome| self.shows(*outcome))
    }
}

impl FromStr for ResultFilter {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|filter| filter.as_str() == value)
            .ok_or_else(|| AppError::field("result", "Choose signed in or failed."))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttemptFilter {
    pub audience: Audience,
    pub result: ResultFilter,
    pub email_hash: Option<[u8; 32]>,
    pub ip: Option<String>,
}

impl AttemptFilter {
    /// What was typed in the search box: a whole email address, or else a
    /// whole IP address. Parts of an email can't be found, as it is not
    /// stored.
    #[must_use]
    pub fn searching(self, text: &str) -> Self {
        let text = text.trim();
        match Email::parse(text) {
            Ok(email) => Self {
                email_hash: Some(email_fingerprint(&email)),
                ..self
            },
            Err(_) => Self {
                ip: (!text.is_empty()).then(|| text.to_lowercase()),
                ..self
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttemptTally {
    pub method: Method,
    pub outcome: Outcome,
    pub device: Device,
    pub count: u64,
}

/// How far people without an account got. Each person counts once per step,
/// by email address. Google and Apple tries that were refused give no
/// address, so they are not in here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Funnel {
    /// Asked for a code or sent the sign-up form.
    pub started: u64,
    /// Sent the form, entered a code, or came with Google or Apple.
    pub entered: u64,
    pub created: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_names_are_unique_and_read_back() {
        for outcome in Outcome::ALL {
            assert_eq!(outcome.as_str().parse::<Outcome>().unwrap(), outcome);
        }
        for method in Method::ALL {
            assert_eq!(method.as_str().parse::<Method>().unwrap(), method);
        }
        for device in Device::ALL {
            assert_eq!(device.as_str().parse::<Device>().unwrap(), device);
        }
        for audience in Audience::ALL {
            assert_eq!(audience.as_str().parse::<Audience>().unwrap(), audience);
        }
        assert!("x".parse::<Outcome>().is_err());
    }

    #[test]
    fn devices_are_read_from_the_user_agent() {
        for (agent, device) in [
            ("KMP/1.2.0 (Android 15; Pixel 9)", Device::Android),
            (
                "Mozilla/5.0 (Linux; Android 16) Chrome/140.0 Mobile",
                Device::Android,
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X)",
                Device::Iphone,
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
                Device::Mac,
            ),
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64)", Device::Windows),
            ("Mozilla/5.0 (X11; Linux x86_64)", Device::Linux),
            ("curl/8.7.1", Device::Other),
            ("", Device::Other),
        ] {
            assert_eq!(Device::of(agent), device, "{agent}");
        }
    }

    #[test]
    fn an_outcome_is_a_success_a_failure_or_not_finished() {
        let names =
            |filter: ResultFilter| -> Vec<_> { filter.outcomes().map(Outcome::as_str).collect() };
        assert_eq!(
            names(ResultFilter::SignedIn),
            ["signed_in", "account_created"]
        );
        let failed = names(ResultFilter::Failed);
        assert_eq!(failed.len(), 7);
        assert!(!failed.contains(&"code_sent") && !failed.contains(&"needs_two_step"));
        assert_eq!(names(ResultFilter::All).len(), Outcome::ALL.len());
    }

    #[test]
    fn hints_do_not_show_the_address() {
        for (email, hint) in [
            ("Ada.Lovelace@Example.com", "a***@example.com"),
            ("a@example.com", "a***@example.com"),
            ("আদা@example.com", "আ***@example.com"),
        ] {
            assert_eq!(email_hint(&Email::parse(email).unwrap()), hint);
        }
    }
}
