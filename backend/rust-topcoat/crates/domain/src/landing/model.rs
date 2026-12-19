use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::shared::{check_image_url, check_localized, is_https_url};

pub const MAX_FEATURES: usize = 6;
pub const MAX_SCREENSHOTS: usize = 6;
pub const MAX_STEPS: usize = 4;
pub const MAX_STATS: usize = 4;
pub const MAX_DETAILS: usize = 3;
/// Bullet points per detail row.
pub const DETAIL_POINTS: usize = 3;
pub const MAX_IMAGE_URL_CHARS: usize = 500;
pub const MAX_LINK_CHARS: usize = 500;
/// Enough for an emoji made of several parts.
const MAX_ICON_CHARS: usize = 10;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feature {
    /// An emoji.
    pub icon: String,
    pub title: Localized,
    pub text: Localized,
}

impl Feature {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.icon.trim().is_empty() && self.title.is_empty() && self.text.is_empty()
    }
}

/// A picture of the app, in a row that scrolls sideways on phones.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screenshot {
    pub image_url: String,
    /// What the picture shows, for people who can't see it.
    pub alt: Localized,
}

impl Screenshot {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.image_url.trim().is_empty() && self.alt.is_empty()
    }
}

/// One numbered step of "How it works".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub title: Localized,
    pub text: Localized,
}

impl Step {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.title.is_empty() && self.text.is_empty()
    }
}

/// One short fact in the numbers band under the top of the page: a value
/// ("4") and what it counts ("platforms").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stat {
    pub value: Localized,
    pub label: Localized,
}

impl Stat {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.value.is_empty() && self.label.is_empty()
    }
}

/// One row of "Why people choose it": a heading, a paragraph, up to
/// [`DETAIL_POINTS`] bullet points and an optional picture. Rows alternate
/// sides on wide screens.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Detail {
    pub title: Localized,
    pub text: Localized,
    pub points: Vec<Localized>,
    /// Empty: the points show in a card beside the text.
    pub image_url: String,
    pub image_alt: Localized,
}

impl Detail {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.title.is_empty()
            && self.text.is_empty()
            && self.points.iter().all(Localized::is_empty)
            && self.image_url.trim().is_empty()
            && self.image_alt.is_empty()
    }
}

/// A part of the page admins can leave off ("Show on the page").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandingSection {
    /// The numbers band.
    Stats,
    /// "Why people choose it".
    Details,
    /// "How it works".
    Steps,
    /// The call to action at the end.
    Cta,
}

impl LandingSection {
    pub const ALL: [Self; 4] = [Self::Stats, Self::Details, Self::Steps, Self::Cta];

    /// Its switch in the admin form, e.g. `show_stats`.
    #[must_use]
    pub fn switch_name(self) -> &'static str {
        match self {
            Self::Stats => "show_stats",
            Self::Details => "show_details",
            Self::Steps => "show_steps",
            Self::Cta => "show_cta",
        }
    }
}

/// What admins write. Stored as JSON, so a new field needs no migration: it
/// is empty in what was stored before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LandingContent {
    /// The bar above the menu. Empty: no bar.
    pub announcement: Localized,
    /// See [`is_button_link`]. Empty: the bar is only text.
    pub announcement_link: String,
    /// The small line above the title.
    pub hero_label: Localized,
    pub hero_title: Localized,
    pub hero_subtitle: Localized,
    /// The small line under the buttons: where the app runs.
    pub hero_note: Localized,
    /// Empty: a phone drawn with CSS.
    pub hero_image_url: String,
    /// What the picture shows, for people who can't see it.
    pub hero_image_alt: Localized,
    pub button_label: Localized,
    /// Empty: the store buttons further down.
    pub button_link: String,
    pub features_title: Localized,
    pub features: Vec<Feature>,
    /// The section shows only with screenshots; there are no built-in ones.
    pub screenshots_title: Localized,
    pub screenshots: Vec<Screenshot>,
    pub steps_title: Localized,
    /// Empty: the built-in steps.
    pub steps: Vec<Step>,
    /// The numbers band under the top of the page. Empty: the built-in ones.
    pub stats: Vec<Stat>,
    pub details_title: Localized,
    /// Empty: the built-in rows.
    pub details: Vec<Detail>,
    /// The store buttons band.
    pub closing_title: Localized,
    pub closing_text: Localized,
    /// The call to action at the end of the page, after the questions.
    pub cta_title: Localized,
    pub cta_text: Localized,
    /// Sections left off the page; every other one shows.
    pub hidden_sections: Vec<LandingSection>,
    /// In search results and the browser tab, after the app's name.
    pub seo_title: Localized,
    /// In search results and link previews.
    pub seo_description: Localized,
    /// The picture of link previews. Empty: the template's own
    /// (`assets/images/share.png`).
    pub share_image_url: String,
    pub share_image_alt: Localized,
}

/// The content and which save it is from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    pub content: LandingContent,
    /// Goes up by one on every save; 0 before the first one.
    pub revision: u32,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Where a button may lead: `https://…`, a path on this site (`/contact`) or
/// a part of the page (`#features`). Refuses `javascript:`, `http://` and
/// `//other-site`.
#[must_use]
pub fn is_button_link(value: &str) -> bool {
    let is_clean = !value
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\');
    is_clean
        && (is_https_url(value)
            || (value.starts_with('/') && !value.starts_with("//"))
            || (value.starts_with('#') && value.len() > 1))
}

impl LandingContent {
    /// Whether `section` is on the page.
    #[must_use]
    pub fn shows(&self, section: LandingSection) -> bool {
        !self.hidden_sections.contains(&section)
    }

    /// Every field that has a built-in text when it is empty.
    fn texts_mut(&mut self) -> [&mut Localized; 15] {
        [
            &mut self.hero_note,
            &mut self.details_title,
            &mut self.cta_title,
            &mut self.cta_text,
            &mut self.hero_label,
            &mut self.hero_title,
            &mut self.hero_subtitle,
            &mut self.button_label,
            &mut self.features_title,
            &mut self.screenshots_title,
            &mut self.steps_title,
            &mut self.closing_title,
            &mut self.closing_text,
            &mut self.seo_title,
            &mut self.seo_description,
        ]
    }

    /// Empty fields take the text of `built_in`.
    #[must_use]
    pub fn or(mut self, mut built_in: Self) -> Self {
        for (text, default) in self.texts_mut().into_iter().zip(built_in.texts_mut()) {
            if text.is_empty() {
                std::mem::swap(text, default);
            }
        }
        if self.features.is_empty() {
            self.features = built_in.features;
        }
        if self.steps.is_empty() {
            self.steps = built_in.steps;
        }
        if self.stats.is_empty() {
            self.stats = built_in.stats;
        }
        if self.details.is_empty() {
            self.details = built_in.details;
        }
        self
    }

    /// The reverse of [`Self::or`]: what equals `built_in` becomes empty.
    #[must_use]
    pub fn without(mut self, mut built_in: Self) -> Self {
        for (text, default) in self.texts_mut().into_iter().zip(built_in.texts_mut()) {
            if text == default {
                *text = Localized::new();
            }
        }
        if self.features == built_in.features {
            self.features.clear();
        }
        if self.steps == built_in.steps {
            self.steps.clear();
        }
        if self.stats == built_in.stats {
            self.stats.clear();
        }
        if self.details == built_in.details {
            self.details.clear();
        }
        self
    }

    /// Without texts in languages that are not offered; the default one takes
    /// the English text when it has none.
    #[must_use]
    pub(super) fn in_languages(mut self, locales: &Locales) -> Self {
        let default = locales.default_locale().as_str();
        let keep = |text: &mut Localized| {
            let fallback = text.exact(default).or_else(|| text.exact("en"));
            let start = Localized::new().with(default, fallback.unwrap_or_default());
            *text = text
                .iter()
                .filter(|(locale, _)| locales.find(locale).is_some())
                .fold(start, |kept, (locale, text)| kept.with(locale, text));
        };
        self.texts_mut().into_iter().for_each(keep);
        for feature in &mut self.features {
            keep(&mut feature.title);
            keep(&mut feature.text);
        }
        for screenshot in &mut self.screenshots {
            keep(&mut screenshot.alt);
        }
        for step in &mut self.steps {
            keep(&mut step.title);
            keep(&mut step.text);
        }
        for stat in &mut self.stats {
            keep(&mut stat.value);
            keep(&mut stat.label);
        }
        for detail in &mut self.details {
            keep(&mut detail.title);
            keep(&mut detail.text);
            detail.points.iter_mut().for_each(keep);
            keep(&mut detail.image_alt);
        }
        self
    }

    /// Trims, drops unused features, keeps offered languages only, and checks
    /// every field. A text in any language needs the default one too. Errors
    /// are keyed like the form: `hero_title[en]`, `button_link`,
    /// `feature_0_text[bn]`.
    pub fn validate(self, locales: &Locales) -> AppResult<Self> {
        let mut form = Checker {
            errors: FieldErrors::new(),
            locales,
        };
        let has_image = !self.hero_image_url.trim().is_empty();
        let has_share_image = !self.share_image_url.trim().is_empty();
        let checked = Self {
            announcement: form.text("announcement", self.announcement, 120),
            announcement_link: form.link("announcement_link", &self.announcement_link),
            hero_label: form.text("hero_label", self.hero_label, 60),
            hero_title: form.text("hero_title", self.hero_title, 80),
            hero_subtitle: form.text("hero_subtitle", self.hero_subtitle, 250),
            hero_note: form.text("hero_note", self.hero_note, 120),
            hero_image_url: check_image_url(
                &mut form.errors,
                "hero_image_url",
                &self.hero_image_url,
                MAX_IMAGE_URL_CHARS,
            )
            .unwrap_or_default(),
            hero_image_alt: if has_image {
                form.required_text("hero_image_alt", self.hero_image_alt, 150)
            } else {
                form.text("hero_image_alt", self.hero_image_alt, 150)
            },
            button_label: form.text("button_label", self.button_label, 30),
            button_link: form.link("button_link", &self.button_link),
            features_title: form.text("features_title", self.features_title, 80),
            features: self
                .features
                .into_iter()
                .enumerate()
                .filter(|(_, feature)| !feature.is_empty())
                .map(|(slot, feature)| form.feature(slot, feature))
                .collect(),
            screenshots_title: form.text("screenshots_title", self.screenshots_title, 80),
            screenshots: self
                .screenshots
                .into_iter()
                .enumerate()
                .filter(|(_, screenshot)| !screenshot.is_empty())
                .map(|(slot, screenshot)| form.screenshot(slot, screenshot))
                .collect(),
            steps_title: form.text("steps_title", self.steps_title, 80),
            steps: self
                .steps
                .into_iter()
                .enumerate()
                .filter(|(_, step)| !step.is_empty())
                .map(|(slot, step)| form.step(slot, step))
                .collect(),
            stats: self
                .stats
                .into_iter()
                .enumerate()
                .filter(|(_, stat)| !stat.is_empty())
                .map(|(slot, stat)| form.stat(slot, stat))
                .collect(),
            details_title: form.text("details_title", self.details_title, 80),
            details: self
                .details
                .into_iter()
                .enumerate()
                .filter(|(_, detail)| !detail.is_empty())
                .map(|(slot, detail)| form.detail(slot, detail))
                .collect(),
            closing_title: form.text("closing_title", self.closing_title, 80),
            closing_text: form.text("closing_text", self.closing_text, 300),
            cta_title: form.text("cta_title", self.cta_title, 80),
            cta_text: form.text("cta_text", self.cta_text, 200),
            hidden_sections: {
                let mut hidden = self.hidden_sections;
                hidden.sort_unstable();
                hidden.dedup();
                hidden
            },
            seo_title: form.text("seo_title", self.seo_title, 60),
            seo_description: form.text("seo_description", self.seo_description, 160),
            share_image_url: check_image_url(
                &mut form.errors,
                "share_image_url",
                &self.share_image_url,
                MAX_IMAGE_URL_CHARS,
            )
            .unwrap_or_default(),
            share_image_alt: if has_share_image {
                form.required_text("share_image_alt", self.share_image_alt, 150)
            } else {
                form.text("share_image_alt", self.share_image_alt, 150)
            },
        };
        form.counts(&checked);
        if form.errors.is_empty() {
            Ok(checked)
        } else {
            Err(AppError::Validation(form.errors))
        }
    }
}

/// Checks fields one by one and collects every problem.
struct Checker<'a> {
    errors: FieldErrors,
    locales: &'a Locales,
}

impl Checker<'_> {
    fn problem(&mut self, name: &str, message: String) {
        self.errors
            .entry(name.to_owned())
            .or_default()
            .push(message);
    }

    /// Each list holds at most its limit.
    fn counts(&mut self, content: &LandingContent) {
        let lists = [
            ("features", "features", content.features.len(), MAX_FEATURES),
            (
                "screenshots",
                "screenshots",
                content.screenshots.len(),
                MAX_SCREENSHOTS,
            ),
            ("steps", "steps", content.steps.len(), MAX_STEPS),
            ("stats", "numbers", content.stats.len(), MAX_STATS),
            ("details", "rows", content.details.len(), MAX_DETAILS),
        ];
        for (field, noun, count, max) in lists {
            if count > max {
                self.problem(field, format!("Use at most {max} {noun}."));
            }
        }
    }

    /// May be empty in every language, but not in the default one only.
    fn text(&mut self, name: &str, value: Localized, max: usize) -> Localized {
        let is_used = !value.is_empty();
        check_localized(&mut self.errors, name, value, self.locales, is_used, max)
    }

    fn required_text(&mut self, name: &str, value: Localized, max: usize) -> Localized {
        check_localized(&mut self.errors, name, value, self.locales, true, max)
    }

    fn link(&mut self, name: &str, value: &str) -> String {
        let value = value.trim();
        if value.chars().count() > MAX_LINK_CHARS {
            self.problem(name, format!("Use at most {MAX_LINK_CHARS} characters."));
        } else if !value.is_empty() && !is_button_link(value) {
            self.problem(
                name,
                "Use https://…, a page of this site such as /contact, or a part of this page such as #features.".into(),
            );
        }
        value.to_owned()
    }

    fn feature(&mut self, slot: usize, feature: Feature) -> Feature {
        let name = |field: &str| format!("feature_{slot}_{field}");
        let icon = feature.icon.trim().to_owned();
        if icon.is_empty() {
            self.problem(&name("icon"), "Add an emoji.".into());
        } else if icon.chars().count() > MAX_ICON_CHARS {
            self.problem(&name("icon"), "Use one emoji.".into());
        }
        Feature {
            icon,
            title: self.required_text(&name("title"), feature.title, 60),
            text: self.required_text(&name("text"), feature.text, 200),
        }
    }

    fn screenshot(&mut self, slot: usize, screenshot: Screenshot) -> Screenshot {
        let name = |field: &str| format!("screenshot_{slot}_{field}");
        let url = screenshot.image_url.trim();
        let image_url = if url.is_empty() {
            self.problem(&name("image_url"), "Choose a picture.".into());
            String::new()
        } else {
            check_image_url(
                &mut self.errors,
                &name("image_url"),
                url,
                MAX_IMAGE_URL_CHARS,
            )
            .unwrap_or_default()
        };
        Screenshot {
            image_url,
            alt: self.required_text(&name("alt"), screenshot.alt, 150),
        }
    }

    fn stat(&mut self, slot: usize, stat: Stat) -> Stat {
        let name = |field: &str| format!("stat_{slot}_{field}");
        Stat {
            value: self.required_text(&name("value"), stat.value, 12),
            label: self.required_text(&name("label"), stat.label, 60),
        }
    }

    /// Points are checked where they are in the form (`detail_0_point_2`),
    /// then empty ones are dropped.
    fn detail(&mut self, slot: usize, detail: Detail) -> Detail {
        let name = |field: &str| format!("detail_{slot}_{field}");
        let has_image = !detail.image_url.trim().is_empty();
        let points: Vec<Localized> = detail
            .points
            .into_iter()
            .enumerate()
            .filter(|(_, point)| !point.is_empty())
            .map(|(index, point)| self.required_text(&name(&format!("point_{index}")), point, 80))
            .collect();
        if points.len() > DETAIL_POINTS {
            self.problem(
                &name("points"),
                format!("Use at most {DETAIL_POINTS} points."),
            );
        }
        Detail {
            title: self.required_text(&name("title"), detail.title, 60),
            text: self.required_text(&name("text"), detail.text, 300),
            points,
            image_url: check_image_url(
                &mut self.errors,
                &name("image_url"),
                &detail.image_url,
                MAX_IMAGE_URL_CHARS,
            )
            .unwrap_or_default(),
            image_alt: if has_image {
                self.required_text(&name("image_alt"), detail.image_alt, 150)
            } else {
                self.text(&name("image_alt"), detail.image_alt, 150)
            },
        }
    }

    fn step(&mut self, slot: usize, step: Step) -> Step {
        let name = |field: &str| format!("step_{slot}_{field}");
        Step {
            title: self.required_text(&name("title"), step.title, 60),
            text: self.required_text(&name("text"), step.text, 200),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locales() -> Locales {
        Locales::parse("en,bn").unwrap()
    }

    fn en(text: &str) -> Localized {
        Localized::new().with("en", text)
    }

    fn feature(title: &str) -> Feature {
        Feature {
            icon: "⭐".into(),
            title: en(title),
            text: en("Text"),
        }
    }

    fn errors(content: LandingContent) -> Vec<String> {
        match content.validate(&locales()) {
            Err(AppError::Validation(fields)) => fields.into_keys().collect(),
            other => panic!("expected field errors, got {other:?}"),
        }
    }

    #[test]
    fn buttons_lead_to_https_this_site_or_this_page() {
        for good in ["https://example.com/a", "/contact", "/", "#features"] {
            assert!(is_button_link(good), "{good}");
        }
        for bad in [
            "",
            "#",
            "http://example.com",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "data:text/html,x",
            "//other.example",
            "/\\other.example",
            "/\t/other.example",
            "mailto:a@b.c",
            "contact",
        ] {
            assert!(!is_button_link(bad), "{bad}");
        }
    }

    #[test]
    fn every_problem_is_reported_under_its_form_field() {
        let bad = LandingContent {
            announcement: Localized::new().with("bn", "শুধু বাংলা"),
            announcement_link: "javascript:alert(1)".into(),
            hero_title: en(&"x".repeat(81)),
            hero_image_url: "http://example.com/a.png".into(),
            button_link: "//other.example".into(),
            features: vec![
                Feature::default(),
                Feature {
                    icon: String::new(),
                    title: en("Title"),
                    text: Localized::new(),
                },
            ],
            ..LandingContent::default()
        };

        let mut fields = errors(bad);

        fields.sort();
        assert_eq!(
            fields,
            [
                "announcement[en]",
                "announcement_link",
                "button_link",
                "feature_1_icon",
                "feature_1_text[en]",
                "hero_image_alt[en]",
                "hero_image_url",
                "hero_title[en]",
            ]
        );
    }

    #[test]
    fn unused_features_are_dropped_and_the_order_is_kept() {
        let content = LandingContent {
            features: vec![feature("Second"), Feature::default(), feature("First")],
            ..LandingContent::default()
        };

        let checked = content.validate(&locales()).unwrap();

        let titles: Vec<_> = checked
            .features
            .iter()
            .filter_map(|feature| feature.title.exact("en"))
            .collect();
        assert_eq!(titles, ["Second", "First"]);
    }

    fn screenshot(url: &str, alt: &str) -> Screenshot {
        Screenshot {
            image_url: url.into(),
            alt: if alt.is_empty() {
                Localized::new()
            } else {
                en(alt)
            },
        }
    }

    fn step(title: &str, text: &str) -> Step {
        let text_of = |value: &str| {
            if value.is_empty() {
                Localized::new()
            } else {
                en(value)
            }
        };
        Step {
            title: text_of(title),
            text: text_of(text),
        }
    }

    #[test]
    fn screenshots_and_steps_keep_their_order_and_drop_empty_slots() {
        let content = LandingContent {
            screenshots: vec![
                screenshot("https://cdn.example.com/b.png", "B"),
                screenshot("", ""),
                screenshot("https://cdn.example.com/a.png", "A"),
            ],
            steps: vec![step("", ""), step("Install", "From the store.")],
            ..LandingContent::default()
        };

        let checked = content.validate(&locales()).unwrap();

        let urls: Vec<_> = checked
            .screenshots
            .iter()
            .map(|s| s.image_url.as_str())
            .collect();
        assert_eq!(
            urls,
            [
                "https://cdn.example.com/b.png",
                "https://cdn.example.com/a.png"
            ]
        );
        assert_eq!(checked.steps, [step("Install", "From the store.")]);
    }

    #[test]
    fn a_screenshot_needs_a_safe_picture_and_its_description_and_a_step_both_texts() {
        let content = LandingContent {
            screenshots: vec![
                screenshot("http://cdn.example.com/a.png", "A"),
                screenshot("", "Only a description"),
                screenshot("https://cdn.example.com/c.png", ""),
            ],
            steps: vec![step("Install", ""), step("", "Text")],
            ..LandingContent::default()
        };

        let mut fields = errors(content);

        fields.sort();
        assert_eq!(
            fields,
            [
                "screenshot_0_image_url",
                "screenshot_1_image_url",
                "screenshot_2_alt[en]",
                "step_0_text[en]",
                "step_1_title[en]",
            ]
        );
    }

    #[test]
    fn at_most_six_screenshots_and_four_steps() {
        let content = LandingContent {
            screenshots: vec![
                screenshot("https://cdn.example.com/a.png", "A");
                MAX_SCREENSHOTS + 1
            ],
            steps: vec![step("Do", "It"); MAX_STEPS + 1],
            ..LandingContent::default()
        };
        let mut fields = errors(content);
        fields.sort();
        assert_eq!(fields, ["screenshots", "steps"]);
    }

    #[test]
    fn screenshots_have_no_built_in_ones_but_every_other_section_does() {
        let locales = locales();
        let built_in = LandingContent::built_in("KMP.BD", &locales);
        assert_eq!(built_in.screenshots, []);
        assert!(!built_in.screenshots_title.is_empty());
        assert_eq!(built_in.steps.len(), 3);
        assert_eq!(built_in.stats.len(), 3);
        assert_eq!(built_in.details.len(), 3);
        assert!(
            built_in
                .details
                .iter()
                .all(|detail| detail.points.len() == DETAIL_POINTS)
        );
        for text in [
            &built_in.details_title,
            &built_in.cta_title,
            &built_in.cta_text,
        ] {
            assert!(text.exact("en").is_some() && text.exact("bn").is_some());
        }
        assert!(
            LandingSection::ALL
                .iter()
                .all(|section| built_in.shows(*section)),
            "every section shows on a new site"
        );
    }

    fn stat(value: &str, label: &str) -> Stat {
        let text_of = |v: &str| {
            if v.is_empty() {
                Localized::new()
            } else {
                en(v)
            }
        };
        Stat {
            value: text_of(value),
            label: text_of(label),
        }
    }

    fn detail(title: &str, points: &[&str]) -> Detail {
        Detail {
            title: if title.is_empty() {
                Localized::new()
            } else {
                en(title)
            },
            text: en("Text"),
            points: points
                .iter()
                .map(|point| {
                    if point.is_empty() {
                        Localized::new()
                    } else {
                        en(point)
                    }
                })
                .collect(),
            ..Detail::default()
        }
    }

    #[test]
    fn numbers_and_detail_rows_are_checked_under_their_form_fields() {
        let content = LandingContent {
            stats: vec![stat("4", ""), stat(&"9".repeat(13), "platforms")],
            details: vec![
                detail("", &["One"]),
                Detail {
                    image_url: "https://cdn.example.com/a.png".into(),
                    ..detail("With picture", &["", &"x".repeat(81)])
                },
            ],
            cta_title: en(&"x".repeat(81)),
            ..LandingContent::default()
        };

        let mut fields = errors(content);

        fields.sort();
        assert_eq!(
            fields,
            [
                "cta_title[en]",
                "detail_0_title[en]",
                "detail_1_image_alt[en]",
                "detail_1_point_1[en]",
                "stat_0_label[en]",
                "stat_1_value[en]",
            ]
        );
    }

    #[test]
    fn detail_rows_drop_empty_points_and_empty_rows_and_keep_their_order() {
        let content = LandingContent {
            details: vec![
                detail("Second", &["", "B", ""]),
                Detail::default(),
                detail("First", &["A"]),
            ],
            stats: vec![Stat::default(), stat("4", "platforms")],
            ..LandingContent::default()
        };

        let checked = content.validate(&locales()).unwrap();

        let titles: Vec<_> = checked
            .details
            .iter()
            .filter_map(|detail| detail.title.exact("en"))
            .collect();
        assert_eq!(titles, ["Second", "First"]);
        assert_eq!(checked.details[0].points, [en("B")]);
        assert_eq!(checked.stats, [stat("4", "platforms")]);
    }

    #[test]
    fn at_most_four_numbers_three_rows_and_three_points() {
        let content = LandingContent {
            stats: vec![stat("1", "One"); MAX_STATS + 1],
            details: vec![detail("Row", &["A", "B", "C", "D"]); MAX_DETAILS + 1],
            ..LandingContent::default()
        };
        let mut fields = errors(content);
        fields.sort();
        fields.dedup();
        assert_eq!(
            fields,
            [
                "detail_0_points",
                "detail_1_points",
                "detail_2_points",
                "detail_3_points",
                "details",
                "stats"
            ]
        );
    }

    #[test]
    fn empty_lists_take_the_built_in_ones_and_switches_are_kept() {
        let locales = locales();
        let built_in = LandingContent::built_in("KMP.BD", &locales);
        let written = LandingContent {
            hidden_sections: vec![LandingSection::Stats],
            details: vec![detail("Ours", &["A"])],
            ..LandingContent::default()
        };

        let shown = written.clone().or(built_in.clone());

        assert_eq!(shown.steps, built_in.steps);
        assert_eq!(shown.stats, built_in.stats);
        assert_eq!(shown.details, written.details);
        assert!(!shown.shows(LandingSection::Stats));
        assert!(shown.shows(LandingSection::Cta));
        assert_eq!(shown.cta_title, built_in.cta_title);
        assert_eq!(shown.without(built_in), written);
    }

    #[test]
    fn at_most_six_features() {
        let content = LandingContent {
            features: vec![feature("One"); MAX_FEATURES + 1],
            ..LandingContent::default()
        };
        assert_eq!(errors(content), ["features"]);
    }

    #[test]
    fn empty_fields_take_the_built_in_text_and_back() {
        let locales = locales();
        let built_in = LandingContent::built_in("KMP.BD", &locales);
        let written = LandingContent {
            hero_title: en("Our title"),
            ..LandingContent::default()
        };

        let shown = written.clone().or(built_in.clone());

        assert_eq!(shown.hero_title, en("Our title"));
        assert_eq!(shown.features, built_in.features);
        assert!(shown.announcement.is_empty(), "no built-in announcement");
        assert_eq!(shown.without(built_in), written);
    }

    #[test]
    fn the_built_in_content_passes_its_own_rules_in_any_language() {
        for offered in ["en,bn", "bn", "en", "fr,bn"] {
            let locales = Locales::parse(offered).unwrap();
            let content = LandingContent::built_in("KMP.BD", &locales);
            assert_eq!(content.features.len(), MAX_FEATURES);
            assert_eq!(content.clone().validate(&locales).unwrap(), content);
        }
    }

    #[test]
    fn content_stored_before_a_field_existed_still_reads() {
        let old: LandingContent =
            serde_json::from_str(r#"{"hero_title": {"en": "Hi"}, "gone": 1}"#).unwrap();
        assert_eq!(old.hero_title, en("Hi"));
        assert!(old.closing_text.is_empty());
        assert!(old.stats.is_empty() && old.details.is_empty());
        assert_eq!(old.hidden_sections, []);
        let stored: LandingContent =
            serde_json::from_str(r#"{"hidden_sections": ["stats", "cta"]}"#).unwrap();
        assert!(!stored.shows(LandingSection::Stats) && !stored.shows(LandingSection::Cta));
        assert!(stored.shows(LandingSection::Steps));
    }
}
