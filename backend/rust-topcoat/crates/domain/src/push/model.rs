use std::{collections::BTreeMap, fmt, str::FromStr};

use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{
    app_status::Platform,
    shared::{check_image_url, check_localized, is_https_url},
};

/// Shown in full on most phones; FCM allows more.
pub const MAX_TITLE_CHARS: usize = 65;
pub const MAX_BODY_CHARS: usize = 240;
pub const MAX_URL_CHARS: usize = 500;
/// A page parameter, such as a notice id.
pub const MAX_PARAM_CHARS: usize = 100;
/// Events in one `POST /api/v1/push/events`.
pub const MAX_EVENTS_PER_CALL: usize = 50;
/// One user's devices a test send reaches at most.
pub const MAX_TEST_DEVICES: usize = 10;
/// Test devices a test send reaches at most.
pub const MAX_TEST_GROUP: usize = 50;

/// Where a push is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PushStatus {
    /// Being written; can be edited, tested, sent or deleted.
    Draft,
    /// Waits for its time; can still be edited or taken back to a draft.
    Scheduled,
    /// Going out now.
    Sending,
    /// Every recipient was tried.
    Sent,
    /// An admin stopped it while sending; the rest never got it.
    Stopped,
}

impl PushStatus {
    pub const ALL: [Self; 5] = [
        Self::Draft,
        Self::Scheduled,
        Self::Sending,
        Self::Sent,
        Self::Stopped,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Scheduled => "scheduled",
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Stopped => "stopped",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Scheduled => "Scheduled",
            Self::Sending => "Sending",
            Self::Sent => "Sent",
            Self::Stopped => "Stopped",
        }
    }

    /// Content and audience may still change.
    #[must_use]
    pub fn is_editable(self) -> bool {
        matches!(self, Self::Draft | Self::Scheduled)
    }
}

impl FromStr for PushStatus {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
            .ok_or_else(|| AppError::field("status", "Unknown push status."))
    }
}

/// App pages a push may open. The keys are the contract with the app
/// (`target` in the push data); never rename one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeepLinkScreen {
    Home,
    Notices,
    NoticeDetails,
    Profile,
    Settings,
    More,
}

impl DeepLinkScreen {
    pub const ALL: [Self; 6] = [
        Self::Home,
        Self::Notices,
        Self::NoticeDetails,
        Self::Profile,
        Self::Settings,
        Self::More,
    ];

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Notices => "notices",
            Self::NoticeDetails => "notice_details",
            Self::Profile => "profile",
            Self::Settings => "settings",
            Self::More => "more",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Notices => "Notification list",
            Self::NoticeDetails => "One notice",
            Self::Profile => "Profile",
            Self::Settings => "Settings",
            Self::More => "More",
        }
    }

    /// The parameter the page needs, and what it is, for the form.
    #[must_use]
    pub fn param(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::NoticeDetails => Some(("id", "Notice id")),
            _ => None,
        }
    }

    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|screen| screen.key() == key)
    }
}

/// What a tap on the push does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushAction {
    /// Opens the app's notification list at this push (`default`).
    Inbox,
    /// Opens an app page (`deeplink`), with its parameter when it needs one.
    Screen {
        screen: DeepLinkScreen,
        param: Option<String>,
    },
    /// Opens the store page to update the app (`app_update`). The app takes
    /// the store address from its release policy, never from the push.
    AppUpdate,
    /// Opens an `https://` page in the in-app browser (`web_url`).
    WebUrl(String),
}

impl PushAction {
    /// The form's choices: `(value, label)`.
    pub const KINDS: [(&'static str, &'static str); 4] = [
        ("default", "Open the notification list"),
        ("deeplink", "Open a page of the app"),
        ("app_update", "Open the store to update"),
        ("web_url", "Open a web page"),
    ];

    /// `type` in the push data.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Inbox => "default",
            Self::Screen { .. } => "deeplink",
            Self::AppUpdate => "app_update",
            Self::WebUrl(_) => "web_url",
        }
    }

    /// The data keys besides `type`: `target` and `params` (JSON) for a page,
    /// `url` for a web page.
    #[must_use]
    pub fn data(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::Inbox | Self::AppUpdate => Vec::new(),
            Self::Screen { screen, param } => {
                let params = match (screen.param(), param) {
                    (Some((name, _)), Some(value)) => {
                        serde_json::json!({ name: value }).to_string()
                    }
                    _ => "{}".to_owned(),
                };
                vec![("target", screen.key().to_owned()), ("params", params)]
            }
            Self::WebUrl(url) => vec![("url", url.clone())],
        }
    }

    /// "Opens Settings", "Opens https://…", for lists.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Inbox => "Opens the notification list".to_owned(),
            Self::Screen { screen, param } => match param {
                Some(param) => format!("Opens {} ({param})", screen.label()),
                None => format!("Opens {}", screen.label()),
            },
            Self::AppUpdate => "Opens the store to update".to_owned(),
            Self::WebUrl(url) => format!("Opens {url}"),
        }
    }
}

/// Who gets the push: devices with a push token on Android or iOS, narrowed
/// by every filter that is set.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Audience {
    /// Android and/or iOS; empty means both.
    pub platforms: Vec<Platform>,
    /// Language codes (`bn`); empty means every language. A device matches
    /// by its language without the region (`bn-BD` → `bn`).
    pub locales: Vec<String>,
    /// Only this app user's devices.
    pub user: Option<AudienceUser>,
    /// Only devices with a signed-in user.
    pub signed_in_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudienceUser {
    pub id: Uuid,
    pub email: String,
}

/// Platforms that can get a push.
pub const PUSH_PLATFORMS: [Platform; 2] = [Platform::Android, Platform::Ios];

impl Audience {
    /// "Everyone", or "Android · Bangla · signed-in users".
    #[must_use]
    pub fn summary(&self, locales: &Locales) -> String {
        if let Some(user) = &self.user {
            return format!("Devices of {}", user.email);
        }
        let mut parts = Vec::new();
        if !self.platforms.is_empty() {
            parts.push(
                self.platforms
                    .iter()
                    .map(|platform| platform.label())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if !self.locales.is_empty() {
            parts.push(
                self.locales
                    .iter()
                    .map(|code| {
                        locales
                            .all()
                            .iter()
                            .find(|locale| locale.as_str() == code)
                            .map_or(code.as_str(), |locale| locale.native_name())
                            .to_owned()
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if self.signed_in_only {
            parts.push("signed-in users".to_owned());
        }
        if parts.is_empty() {
            "Everyone".to_owned()
        } else {
            parts.join(" · ")
        }
    }

    /// Whether a device is in the audience, as the SQL query decides.
    #[must_use]
    pub fn includes(
        &self,
        platform: Platform,
        locale: Option<&str>,
        user_id: Option<Uuid>,
    ) -> bool {
        let platforms = if self.platforms.is_empty() {
            &PUSH_PLATFORMS[..]
        } else {
            &self.platforms[..]
        };
        let language = locale
            .map(|locale| {
                locale
                    .split(['-', '_'])
                    .next()
                    .unwrap_or_default()
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();
        platforms.contains(&platform)
            && (self.locales.is_empty() || self.locales.contains(&language))
            && (!self.signed_in_only || user_id.is_some())
            && self
                .user
                .as_ref()
                .is_none_or(|user| Some(user.id) == user_id)
    }
}

/// Counts for one push, in all and per platform.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushStats {
    pub total: PushCounts,
    pub by_platform: Vec<(Platform, PushCounts)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PushCounts {
    /// Devices chosen when sending started.
    pub targeted: u64,
    /// Accepted by FCM.
    pub sent: u64,
    /// Refused by FCM (bad or expired token, …).
    pub failed: u64,
    /// The app reported it arrived (Android only: iOS shows it without the
    /// app running).
    pub received: u64,
    /// Tapped in the tray or the app's list.
    pub opened: u64,
}

impl PushCounts {
    /// Opened ÷ sent, as a whole percentage; `None` before anything was sent.
    #[must_use]
    pub fn open_rate(&self) -> Option<u64> {
        (self.sent > 0).then(|| self.opened * 100 / self.sent)
    }

    /// Not tried yet.
    #[must_use]
    pub fn pending(&self) -> u64 {
        self.targeted.saturating_sub(self.sent + self.failed)
    }
}

/// A push campaign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    pub id: Uuid,
    pub title: Localized,
    pub body: Localized,
    /// `https://…` or a media library path.
    pub image_url: Option<String>,
    pub action: PushAction,
    pub audience: Audience,
    pub status: PushStatus,
    /// When to send; `None` sends at once.
    pub scheduled_at: Option<DateTime<Utc>>,
    /// When sending started.
    pub sent_at: Option<DateTime<Utc>>,
    /// When the last recipient was tried, or it was stopped.
    pub finished_at: Option<DateTime<Utc>>,
    /// Why sending is waiting (FCM down, …), for the admin.
    pub last_error: Option<String>,
    pub stats: PushStats,
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<Uuid>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

impl Keyed for Push {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.created_at,
            id: self.id,
        }
    }
}

/// The list's filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PushFilter {
    pub status: Option<PushStatus>,
}

/// The form, as typed. The service checks it and finds the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushInput {
    pub title: Localized,
    pub body: Localized,
    pub image_url: String,
    /// One of [`PushAction::KINDS`].
    pub action: String,
    /// A [`DeepLinkScreen`] key (`deeplink` only).
    pub screen: String,
    /// The page's parameter (`deeplink` only).
    pub param: String,
    /// `web_url` only.
    pub url: String,
    pub platforms: Vec<Platform>,
    pub locales: Vec<String>,
    /// An app user's email; empty for everyone.
    pub user_email: String,
    pub signed_in_only: bool,
    pub scheduled_at: Option<DateTime<Utc>>,
}

/// A checked [`PushInput`], except the user, which needs a lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidPush {
    pub title: Localized,
    pub body: Localized,
    pub image_url: Option<String>,
    pub action: PushAction,
    pub platforms: Vec<Platform>,
    pub locales: Vec<String>,
    pub user_email: Option<String>,
    pub signed_in_only: bool,
    pub scheduled_at: Option<DateTime<Utc>>,
}

impl PushInput {
    /// Every problem at once, keyed by form field (`title[en]`, `url`, …).
    pub fn validate(self, locales: &Locales, now: DateTime<Utc>) -> AppResult<ValidPush> {
        let mut errors = FieldErrors::new();
        let title = check_localized(
            &mut errors,
            "title",
            self.title,
            locales,
            true,
            MAX_TITLE_CHARS,
        );
        let body = check_localized(
            &mut errors,
            "body",
            self.body,
            locales,
            true,
            MAX_BODY_CHARS,
        );
        let image_url = check_image_url(&mut errors, "image_url", &self.image_url, MAX_URL_CHARS);
        let action = read_action(
            &mut errors,
            &self.action,
            &self.screen,
            &self.param,
            &self.url,
        );
        let mut push_error = |field: &str, message: &str| {
            errors
                .entry(field.to_owned())
                .or_default()
                .push(message.to_owned());
        };
        let platforms: Vec<Platform> = PUSH_PLATFORMS
            .into_iter()
            .filter(|platform| self.platforms.contains(platform))
            .collect();
        if self
            .platforms
            .iter()
            .any(|platform| !PUSH_PLATFORMS.contains(platform))
        {
            push_error("platforms", "Pushes go to Android and iOS only.");
        }
        let mut chosen_locales = Vec::new();
        for code in &self.locales {
            if locales.all().iter().any(|locale| locale.as_str() == code) {
                if !chosen_locales.contains(code) {
                    chosen_locales.push(code.clone());
                }
            } else {
                push_error("locales", &format!("Unknown language `{code}`."));
            }
        }
        // Both platforms or every language is the same as none chosen.
        let platforms = if platforms.len() == PUSH_PLATFORMS.len() {
            Vec::new()
        } else {
            platforms
        };
        if chosen_locales.len() == locales.all().len() {
            chosen_locales.clear();
        }
        let user_email =
            Some(self.user_email.trim().to_lowercase()).filter(|email| !email.is_empty());
        if self.scheduled_at.is_some_and(|at| at <= now) {
            push_error(
                "scheduled_at",
                "Pick a time in the future, or leave it empty to send at once.",
            );
        }
        let Some(action) = action else {
            return Err(AppError::Validation(errors));
        };
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        Ok(ValidPush {
            title,
            body,
            image_url,
            action,
            platforms,
            locales: chosen_locales,
            user_email,
            signed_in_only: self.signed_in_only,
            scheduled_at: self.scheduled_at,
        })
    }
}

impl From<&Push> for PushInput {
    fn from(push: &Push) -> Self {
        let (screen, param, url) = match &push.action {
            PushAction::Screen { screen, param } => (
                screen.key().to_owned(),
                param.clone().unwrap_or_default(),
                String::new(),
            ),
            PushAction::WebUrl(url) => (String::new(), String::new(), url.clone()),
            PushAction::Inbox | PushAction::AppUpdate => Default::default(),
        };
        Self {
            title: push.title.clone(),
            body: push.body.clone(),
            image_url: push.image_url.clone().unwrap_or_default(),
            action: push.action.kind().to_owned(),
            screen,
            param,
            url,
            platforms: push.audience.platforms.clone(),
            locales: push.audience.locales.clone(),
            user_email: push
                .audience
                .user
                .as_ref()
                .map(|user| user.email.clone())
                .unwrap_or_default(),
            signed_in_only: push.audience.signed_in_only,
            scheduled_at: push.scheduled_at,
        }
    }
}

fn read_action(
    errors: &mut FieldErrors,
    kind: &str,
    screen: &str,
    param: &str,
    url: &str,
) -> Option<PushAction> {
    let mut problem = |field: &str, message: &str| {
        errors
            .entry(field.to_owned())
            .or_default()
            .push(message.to_owned());
        None
    };
    match kind {
        "" | "default" => Some(PushAction::Inbox),
        "app_update" => Some(PushAction::AppUpdate),
        "web_url" => {
            let url = url.trim();
            if url.chars().count() > MAX_URL_CHARS {
                problem("url", &format!("Use at most {MAX_URL_CHARS} characters."))
            } else if is_https_url(url) {
                Some(PushAction::WebUrl(url.to_owned()))
            } else {
                problem("url", "Enter an https:// address.")
            }
        }
        "deeplink" => {
            let Some(screen) = DeepLinkScreen::from_key(screen) else {
                return problem("screen", "Choose a page.");
            };
            let param = param.trim();
            match screen.param() {
                None => Some(PushAction::Screen {
                    screen,
                    param: None,
                }),
                Some((_, name)) if param.is_empty() => {
                    problem("param", &format!("Enter the {}.", name.to_lowercase()))
                }
                Some(_)
                    if param.chars().count() > MAX_PARAM_CHARS
                        || param.chars().any(char::is_whitespace) =>
                {
                    problem("param", "Use letters, digits and dashes, without spaces.")
                }
                Some(_) => Some(PushAction::Screen {
                    screen,
                    param: Some(param.to_owned()),
                }),
            }
        }
        _ => problem("action", "Choose what a tap does."),
    }
}

/// One device a push goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipient {
    /// The `push_recipients` row; `None` for a test send.
    pub id: Option<Uuid>,
    pub device_id: Uuid,
    pub platform: Platform,
    pub locale: Option<String>,
    pub token: String,
}

/// One message to FCM, for one device, in its language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingPush {
    pub token: String,
    pub platform: Platform,
    pub push_id: Uuid,
    pub title: String,
    pub body: String,
    /// Absolute `https://` address.
    pub image_url: Option<String>,
    /// Every value the app reads, as strings: `push_id`, `type`, `title`,
    /// `body`, and `image`, `target`, `params`, `url` when set.
    pub data: BTreeMap<String, String>,
}

impl OutgoingPush {
    /// The message for `recipient`, in the device's language (or the
    /// default), with library images made absolute with `base_url`.
    #[must_use]
    pub fn build(push: &Push, recipient: &Recipient, locales: &Locales, base_url: &str) -> Self {
        let locale = locales.negotiate(recipient.locale.as_deref().unwrap_or_default());
        let title = push.title.get(locale, locales).to_owned();
        let body = push.body.get(locale, locales).to_owned();
        let image_url = push.image_url.as_deref().map(|url| {
            if url.starts_with('/') {
                format!("{base_url}{url}")
            } else {
                url.to_owned()
            }
        });
        let mut data = BTreeMap::from([
            ("push_id".to_owned(), push.id.to_string()),
            ("type".to_owned(), push.action.kind().to_owned()),
            ("title".to_owned(), title.clone()),
            ("body".to_owned(), body.clone()),
        ]);
        if let Some(image) = &image_url {
            data.insert("image".to_owned(), image.clone());
        }
        for (key, value) in push.action.data() {
            data.insert(key.to_owned(), value);
        }
        Self {
            token: recipient.token.clone(),
            platform: recipient.platform,
            push_id: push.id,
            title,
            body,
            image_url,
            data,
        }
    }
}

/// What FCM said about one message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendResult {
    Sent,
    /// The token is gone (app uninstalled, token rotated): it is removed
    /// from the device.
    InvalidToken,
    /// This message was refused; others may still go.
    Rejected(String),
    /// Nothing can go now (FCM down, bad credentials): try again later.
    Unavailable(String),
}

/// Whether pushes really leave this server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SenderMode {
    /// FCM, with this Firebase project.
    Live { project_id: String },
    /// Written to the log only (UAT without FCM credentials).
    LogOnly,
    /// Not set up: sending is refused (PROD without credentials).
    Off,
}

impl fmt::Display for SenderMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Live { project_id } => write!(f, "Firebase project {project_id}"),
            Self::LogOnly => f.write_str("log only"),
            Self::Off => f.write_str("off"),
        }
    }
}

/// A tap or arrival the app reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushEventKind {
    /// Arrived on the device (Android).
    Received,
    /// Tapped in the system tray.
    Opened,
    /// Tapped in the app's notification list.
    ListOpened,
}

impl PushEventKind {
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "received" => Some(Self::Received),
            "opened" => Some(Self::Opened),
            "list_opened" => Some(Self::ListOpened),
            _ => None,
        }
    }
}

/// One event from the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushEvent {
    pub push_id: Uuid,
    pub kind: PushEventKind,
    pub at: DateTime<Utc>,
}

/// Who gets a test send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestTarget {
    /// Test devices (UAT or debug builds, and phones admins marked), on
    /// one platform or both.
    TestDevices(Option<Platform>),
    /// One app user's devices, by email.
    User(String),
}

impl TestTarget {
    /// "all test devices", "Android test devices", "devices of a@b.com".
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::TestDevices(None) => "all test devices".to_owned(),
            Self::TestDevices(Some(platform)) => format!("{} test devices", platform.label()),
            Self::User(email) => format!("devices of {}", email.trim().to_lowercase()),
        }
    }
}

/// Test devices that can get a push, per platform.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TestDeviceCounts {
    pub android: u64,
    pub ios: u64,
}

impl TestDeviceCounts {
    #[must_use]
    pub fn total(self) -> u64 {
        self.android + self.ios
    }

    #[must_use]
    pub fn of(self, platform: Option<Platform>) -> u64 {
        match platform {
            None => self.total(),
            Some(Platform::Android) => self.android,
            Some(Platform::Ios) => self.ios,
            Some(_) => 0,
        }
    }
}

/// The outcome of a test send.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestSendReport {
    pub devices: usize,
    pub sent: usize,
    /// Device summary and FCM's reason, for each failure.
    pub failures: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locales() -> Locales {
        Locales::parse("en,bn").unwrap()
    }

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_767_225_600, 0).unwrap()
    }

    fn input() -> PushInput {
        PushInput {
            title: Localized::new().with("en", "Eid offer"),
            body: Localized::new().with("en", "Half price on Pro this week."),
            ..PushInput::default()
        }
    }

    #[test]
    fn a_plain_push_opens_the_list_and_goes_to_everyone() {
        let push = input().validate(&locales(), now()).unwrap();

        assert_eq!(push.action, PushAction::Inbox);
        assert_eq!(push.platforms, []);
        assert_eq!(push.user_email, None);
        assert_eq!(push.scheduled_at, None);
    }

    #[test]
    fn every_problem_is_reported_at_once() {
        let error = PushInput {
            title: Localized::new().with("en", &"x".repeat(MAX_TITLE_CHARS + 1)),
            body: Localized::new(),
            image_url: "http://example.com/a.png".into(),
            action: "web_url".into(),
            url: "javascript:alert(1)".into(),
            platforms: vec![Platform::Web],
            locales: vec!["fr".into()],
            scheduled_at: Some(now()),
            ..PushInput::default()
        }
        .validate(&locales(), now());

        let Err(AppError::Validation(fields)) = error else {
            panic!("{error:?}");
        };
        let mut keys: Vec<&str> = fields.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "body[en]",
                "image_url",
                "locales",
                "platforms",
                "scheduled_at",
                "title[en]",
                "url"
            ]
        );
    }

    #[test]
    fn pages_need_their_parameter() {
        let page = |screen: &str, param: &str| {
            PushInput {
                action: "deeplink".into(),
                screen: screen.into(),
                param: param.into(),
                ..input()
            }
            .validate(&locales(), now())
        };

        assert_eq!(
            page("settings", "ignored").unwrap().action,
            PushAction::Screen {
                screen: DeepLinkScreen::Settings,
                param: None
            }
        );
        assert!(
            matches!(page("notice_details", ""), Err(AppError::Validation(f)) if f["param"][0] == "Enter the notice id.")
        );
        assert!(
            matches!(page("chat", ""), Err(AppError::Validation(f)) if f.contains_key("screen"))
        );
        let notice = page("notice_details", "0190a0a0").unwrap().action;
        assert_eq!(
            notice.data(),
            [
                ("target", "notice_details".to_owned()),
                ("params", r#"{"id":"0190a0a0"}"#.to_owned())
            ]
        );
    }

    #[test]
    fn choosing_everything_means_no_filter() {
        let push = PushInput {
            platforms: vec![Platform::Ios, Platform::Android],
            locales: vec!["bn".into(), "en".into(), "bn".into()],
            ..input()
        }
        .validate(&locales(), now())
        .unwrap();

        assert_eq!(push.platforms, []);
        assert_eq!(push.locales, Vec::<String>::new());
    }

    #[test]
    fn audiences_match_like_the_query() {
        let user = Uuid::now_v7();
        let everyone = Audience::default();
        let bangla_ios = Audience {
            platforms: vec![Platform::Ios],
            locales: vec!["bn".into()],
            ..Audience::default()
        };
        let one_user = Audience {
            user: Some(AudienceUser {
                id: user,
                email: "a@example.com".into(),
            }),
            ..Audience::default()
        };

        assert!(everyone.includes(Platform::Android, None, None));
        assert!(!everyone.includes(Platform::Web, None, None), "no web push");
        assert!(bangla_ios.includes(Platform::Ios, Some("bn-BD"), None));
        assert!(!bangla_ios.includes(Platform::Ios, Some("en"), None));
        assert!(!bangla_ios.includes(Platform::Android, Some("bn"), None));
        assert!(one_user.includes(Platform::Android, None, Some(user)));
        assert!(!one_user.includes(Platform::Android, None, None));
        assert_eq!(bangla_ios.summary(&locales()), "iOS · বাংলা");
        assert_eq!(everyone.summary(&locales()), "Everyone");
        assert_eq!(one_user.summary(&locales()), "Devices of a@example.com");
    }

    #[test]
    fn messages_are_in_the_device_language_with_full_image_urls() {
        let push = Push {
            id: Uuid::nil(),
            title: Localized::new().with("en", "Offer").with("bn", "অফার"),
            body: Localized::new().with("en", "Half price"),
            image_url: Some("/files/public/2026/01/a.png".into()),
            action: PushAction::WebUrl("https://example.com/offer".into()),
            audience: Audience::default(),
            status: PushStatus::Sending,
            scheduled_at: None,
            sent_at: None,
            finished_at: None,
            last_error: None,
            stats: PushStats::default(),
            revision: 1,
            created_at: now(),
            created_by: None,
            updated_at: now(),
            updated_by: None,
        };
        let recipient = Recipient {
            id: None,
            device_id: Uuid::nil(),
            platform: Platform::Android,
            locale: Some("bn-BD".into()),
            token: "token-1".into(),
        };

        let message = OutgoingPush::build(&push, &recipient, &locales(), "https://abc.com");

        assert_eq!(message.title, "অফার");
        assert_eq!(
            message.body, "Half price",
            "falls back to the default language"
        );
        assert_eq!(message.data["type"], "web_url");
        assert_eq!(message.data["url"], "https://example.com/offer");
        assert_eq!(
            message.data["image"],
            "https://abc.com/files/public/2026/01/a.png"
        );
        assert_eq!(message.data["push_id"], Uuid::nil().to_string());
    }

    #[test]
    fn open_rates_and_pending_counts() {
        let counts = PushCounts {
            targeted: 10,
            sent: 8,
            failed: 1,
            received: 6,
            opened: 2,
        };
        assert_eq!(counts.open_rate(), Some(25));
        assert_eq!(counts.pending(), 1);
        assert_eq!(PushCounts::default().open_rate(), None);
    }
}
