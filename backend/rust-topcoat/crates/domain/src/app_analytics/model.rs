use std::{collections::BTreeMap, str::FromStr};

use app_core::error::AppError;
use chrono::{Days, NaiveDate};
use uuid::Uuid;

use crate::{app_status::Platform, shared::sha256};

/// Events read from one request; the rest are dropped.
pub const MAX_PER_REQUEST: usize = 100;
/// The longest name Firebase takes too, so one event fits both.
const MAX_EVENT_CHARS: usize = 40;
const MAX_NAME_CHARS: usize = 80;
const MAX_VERSION_CHARS: usize = 40;

/// Who sends events.
#[derive(Debug, Clone, Default)]
pub struct EventSender {
    /// Counts the install as active. Stored as a hash only.
    pub installation_id: Option<Uuid>,
    /// For the limits only, never stored.
    pub address: Option<String>,
}

/// One event as the app sent it.
#[derive(Debug, Clone, Default)]
pub struct EventInput {
    pub name: String,
    pub screen: Option<String>,
    pub element: Option<String>,
}

/// What an event is about. The names are the app's (`CommonAnalytics`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// `screen_view`, with its screen.
    ScreenView,
    /// `ui_click`, with its screen and element.
    Click,
    /// Everything else: `profile_saved`, `order_cancel_failed`.
    Business,
}

impl EventKind {
    pub const SCREEN_VIEW: &'static str = "screen_view";
    pub const CLICK: &'static str = "ui_click";

    #[must_use]
    pub fn of(name: &str) -> Self {
        match name {
            Self::SCREEN_VIEW => Self::ScreenView,
            Self::CLICK => Self::Click,
            _ => Self::Business,
        }
    }
}

/// What is counted. Parts an event does not have are empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventKey {
    pub name: String,
    pub screen: String,
    pub element: String,
}

/// `snake_case`: a name made by a developer, never text typed by a user.
fn name(value: &str, max: usize) -> Option<String> {
    let value = value.trim();
    (value.len() <= max
        && value.starts_with(|first: char| first.is_ascii_lowercase())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
    .then(|| value.to_owned())
}

impl EventInput {
    /// `None` when a name is missing or is not `snake_case`.
    #[must_use]
    pub fn clean(&self) -> Option<EventKey> {
        let part = |value: &Option<String>| name(value.as_deref()?, MAX_NAME_CHARS);
        let event = name(&self.name, MAX_EVENT_CHARS)?;
        let (screen, element) = match EventKind::of(&event) {
            EventKind::ScreenView => (part(&self.screen)?, String::new()),
            EventKind::Click => (part(&self.screen)?, part(&self.element)?),
            EventKind::Business => (String::new(), String::new()),
        };
        Some(EventKey {
            name: event,
            screen,
            element,
        })
    }
}

/// The usable events of one request, added up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventBatch {
    pub platform: Platform,
    /// "unknown" when the app did not say.
    pub app_version: String,
    /// A hash, so it does not match the installs under Devices by itself.
    pub install: Option<[u8; 32]>,
    pub counts: BTreeMap<EventKey, u32>,
}

impl EventBatch {
    #[must_use]
    pub fn new(
        platform: Platform,
        app_version: &str,
        installation_id: Option<Uuid>,
        events: &[EventInput],
    ) -> Self {
        let mut counts = BTreeMap::new();
        for key in events
            .iter()
            .take(MAX_PER_REQUEST)
            .filter_map(EventInput::clean)
        {
            *counts.entry(key).or_default() += 1;
        }
        let version: String = app_version
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || "._-+".contains(*c))
            .take(MAX_VERSION_CHARS)
            .collect();
        Self {
            platform,
            app_version: if version.is_empty() {
                "unknown".to_owned()
            } else {
                version
            },
            install: installation_id.map(|id| sha256(&["app_analytics", &id.to_string()])),
            counts,
        }
    }

    #[must_use]
    pub fn events(&self) -> usize {
        self.counts.values().map(|count| *count as usize).sum()
    }
}

/// How often something happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventCount {
    pub key: EventKey,
    pub count: u64,
}

/// Active installs on one platform and version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionCount {
    pub platform: Platform,
    pub app_version: String,
    pub installs: u64,
}

/// The days a report covers, today included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    Week,
    #[default]
    Month,
    Quarter,
}

impl Period {
    pub const ALL: [Self; 3] = [Self::Week, Self::Month, Self::Quarter];

    #[must_use]
    pub fn days(self) -> u64 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
            Self::Quarter => 90,
        }
    }

    #[must_use]
    pub fn first_day(self, today: NaiveDate) -> NaiveDate {
        today - Days::new(self.days() - 1)
    }
}

impl FromStr for Period {
    type Err = AppError;

    /// The number of days: "7", "30" or "90".
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|period| period.days().to_string() == value)
            .ok_or_else(|| AppError::field("days", "Choose 7, 30 or 90 days."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(name: &str, screen: &str, element: &str) -> EventInput {
        let part = |value: &str| (!value.is_empty()).then(|| value.to_owned());
        EventInput {
            name: name.into(),
            screen: part(screen),
            element: part(element),
        }
    }

    #[test]
    fn only_plain_names_are_counted() {
        for (input, usable) in [
            (event("screen_view", "profile_details", ""), true),
            (event("screen_view", "", ""), false),
            (event("ui_click", "profile", "save_button"), true),
            (event("ui_click", "profile", ""), false),
            (event("ui_click", "profile", "ada@example.com"), false),
            (event("order_cancelled", "", ""), true),
            (event("Order cancelled", "", ""), false),
            (event("8801700000000", "", ""), false),
            (event(&"x".repeat(41), "", ""), false),
        ] {
            assert_eq!(input.clean().is_some(), usable, "{input:?}");
        }
    }

    #[test]
    fn business_events_are_counted_without_their_screen() {
        let key = event("order_cancelled", "orders", "x").clean().unwrap();
        assert_eq!((key.screen.as_str(), key.element.as_str()), ("", ""));
    }

    #[test]
    fn a_batch_adds_up_and_is_cut() {
        let id = Uuid::now_v7();
        let mut events = vec![event("screen_view", "home", ""); MAX_PER_REQUEST - 1];
        events.push(event("bad name", "", ""));
        events.push(event("too_late", "", ""));
        let batch = EventBatch::new(Platform::Ios, " 1.2 <b>", Some(id), &events);

        assert_eq!(batch.counts.len(), 1);
        assert_eq!(batch.events(), MAX_PER_REQUEST - 1);
        assert_eq!(batch.app_version, "1.2b");
        let nameless = EventBatch::new(Platform::Ios, "", None, &[]);
        assert_eq!(nameless.app_version, "unknown");
        assert_ne!(batch.install, None);
    }

    #[test]
    fn a_period_includes_today() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 10).unwrap();
        let first = "7".parse::<Period>().unwrap().first_day(today);
        assert_eq!(first, NaiveDate::from_ymd_opt(2026, 1, 4).unwrap());
        assert!("8".parse::<Period>().is_err());
    }
}
