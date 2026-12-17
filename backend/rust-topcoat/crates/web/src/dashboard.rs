//! What each feature shows on the dashboard (`GET /admin`).
//!
//! A feature declares `pub const DASHBOARD: DashboardPart` next to its
//! `MODULE`, and [`parts`] lists them. A part shows only to admins who may
//! open the feature's page, and returns an empty [`Summary`] while the feature
//! is turned off. One that can't be loaded says so on its own card; the rest
//! of the dashboard still works.
//!
//! See `docs/features/dashboard.md`.

use std::pin::Pin;

use app_core::error::AppResult;
use chrono::NaiveDate;
use futures_util::{StreamExt as _, stream};
use topcoat::context::Cx;

use crate::{
    app::admin,
    auth::can,
    modules::{NavEntry, WebModule},
};

/// Parts loaded at the same time. Each needs a database connection, and other
/// requests need some too.
const AT_ONCE: usize = 4;

/// The headings, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    People,
    Usage,
    Health,
}

impl Group {
    pub const ALL: [Self; 3] = [Self::People, Self::Usage, Self::Health];

    #[must_use]
    pub fn heading(self) -> &'static str {
        match self {
            Self::People => "People",
            Self::Usage => "App and website",
            Self::Health => "Health",
        }
    }
}

/// One number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub label: &'static str,
    pub value: String,
    pub hint: String,
    /// Marks the card, for example while there are new errors.
    pub needs_look: bool,
}

impl Card {
    pub fn new(label: &'static str, value: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            label,
            value: value.into(),
            hint: hint.into(),
            needs_look: false,
        }
    }

    #[must_use]
    pub fn needs_look(self, needs_look: bool) -> Self {
        Self { needs_look, ..self }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chart {
    pub title: &'static str,
    pub days: Vec<(NaiveDate, u64)>,
    /// The days can't be added up ([`crate::ui::day_chart`]).
    pub distinct: bool,
}

/// What a part shows now. Empty: nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub cards: Vec<Card>,
    pub chart: Option<Chart>,
}

impl From<Card> for Summary {
    fn from(card: Card) -> Self {
        Self {
            cards: vec![card],
            chart: None,
        }
    }
}

pub type SummaryFuture<'a> = Pin<Box<dyn Future<Output = AppResult<Summary>> + Send + 'a>>;

#[derive(Clone, Copy)]
pub struct DashboardPart {
    /// Its first sidebar entry has the link and the permission of the cards.
    pub module: WebModule,
    pub group: Group,
    /// `|cx| Box::pin(summary(cx))`
    pub load: for<'a> fn(&'a Cx) -> SummaryFuture<'a>,
}

impl DashboardPart {
    fn entry(&self) -> &'static NavEntry {
        &self.module.nav[0]
    }
}

/// Every part; the order inside a group is the order of the cards.
#[must_use]
pub fn parts() -> Vec<DashboardPart> {
    vec![
        admin::users::DASHBOARD,
        admin::devices::DASHBOARD,
        admin::login_analytics::DASHBOARD,
        admin::feedback::DASHBOARD,
        admin::app_analytics::DASHBOARD,
        admin::web_analytics::DASHBOARD,
        admin::push::DASHBOARD,
        admin::system_health::DASHBOARD,
        admin::app_errors::DASHBOARD,
        admin::server_errors::DASHBOARD,
        admin::outgoing_calls::DASHBOARD,
        admin::rate_limits::DASHBOARD,
        admin::app_status::DASHBOARD,
    ]
}

/// A part that has something to show.
pub struct Loaded {
    pub group: Group,
    pub url: String,
    pub summary: Summary,
}

/// The parts this admin may see, without the empty ones.
pub async fn load(cx: &Cx) -> Vec<Loaded> {
    let allowed = parts()
        .into_iter()
        .filter(|part| part.entry().permission.is_none_or(|needed| can(cx, needed)));
    stream::iter(allowed)
        .map(|part| async move {
            Loaded {
                group: part.group,
                url: (part.entry().href)(cx),
                summary: or_failed_card(part.entry().label, (part.load)(cx).await),
            }
        })
        .buffered(AT_ONCE)
        .filter(|loaded| {
            let shows = !loaded.summary.cards.is_empty();
            async move { shows }
        })
        .collect()
        .await
}

fn or_failed_card(label: &'static str, loaded: AppResult<Summary>) -> Summary {
    loaded.unwrap_or_else(|error| {
        tracing::error!(%error, part = label, "a part of the dashboard was not loaded");
        Card::new(label, "–", "Could not be loaded.")
            .needs_look(true)
            .into()
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use app_core::error::AppError;

    use super::*;
    use crate::modules::modules;

    #[test]
    fn every_part_belongs_to_a_module_and_needs_its_permission() {
        let known: BTreeSet<_> = modules().iter().map(|module| module.key).collect();
        let mut seen = BTreeSet::new();
        for part in parts() {
            let key = part.module.key;
            assert!(known.contains(key), "`{key}` is not in app_web::modules");
            assert!(seen.insert(key), "`{key}` is listed twice");
            assert!(
                part.entry().permission.is_some(),
                "`{key}` has no permission"
            );
        }
    }

    #[test]
    fn a_part_that_fails_says_so_without_details() {
        let summary = or_failed_card("App errors", Err(AppError::internal("secret table")));
        let [card] = &summary.cards[..] else {
            panic!("one card");
        };
        assert!(card.needs_look && card.label == "App errors");
        assert!(!format!("{card:?}").contains("secret"));
    }
}
