use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::shared::check_markdown;

/// Pages per deployment, so the admin list and the sitemap stay small.
pub const MAX_PAGES: u32 = 200;
pub const MAX_SLUG_CHARS: usize = 60;
pub const MAX_TITLE_CHARS: usize = 120;
/// Search engines show about 160 characters.
pub const MAX_DESCRIPTION_CHARS: usize = 200;
pub const MAX_BODY_CHARS: usize = 100_000;

/// Slugs a page may not use: the site's own top-level paths, and the
/// Privacy policy and Terms, which have their own versioned module.
/// Language codes (`en`, `bn`) are refused too, as `/bn/about` is Bangla.
pub const RESERVED_SLUGS: &[&str] = &[
    "admin", "api", "auth", "files", "health", "static", "privacy", "terms", "legal", "sitemap",
    "robots", "uat", "prod", "www", "index", "home",
];

/// One page, with every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: Uuid,
    pub slug: String,
    pub title: Localized,
    /// For search results and link previews; empty means the site default.
    pub description: Localized,
    /// Markdown in the allowed subset.
    pub body: Localized,
    pub published: bool,
    /// Goes up by one on every save; a save based on an older revision is
    /// refused.
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

/// A row of the admin list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSummary {
    pub id: Uuid,
    pub slug: String,
    pub title: Localized,
    /// The languages the body is written in, for the sitemap and the list.
    pub languages: Vec<String>,
    pub published: bool,
    pub updated_at: DateTime<Utc>,
}

impl From<&Page> for PageSummary {
    fn from(page: &Page) -> Self {
        Self {
            id: page.id,
            slug: page.slug.clone(),
            title: page.title.clone(),
            languages: page
                .body
                .iter()
                .map(|(locale, _)| locale.to_owned())
                .collect(),
            published: page.published,
            updated_at: page.updated_at,
        }
    }
}

/// What an admin submits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageInput {
    pub slug: String,
    pub title: Localized,
    pub description: Localized,
    pub body: Localized,
    pub published: bool,
}

/// `None` when `slug` is a valid, free-to-use page slug; otherwise why not.
#[must_use]
pub fn check_slug(slug: &str, locales: &Locales) -> Option<&'static str> {
    let well_formed = !slug.is_empty()
        && slug.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
    if !well_formed {
        return Some("Use lower-case letters, digits and single dashes, such as about-us.");
    }
    if slug.chars().count() > MAX_SLUG_CHARS {
        return Some("Use at most 60 characters.");
    }
    if RESERVED_SLUGS.contains(&slug)
        || locales
            .all()
            .iter()
            .any(|locale| locale.as_str().eq_ignore_ascii_case(slug))
    {
        return Some("This address is used by the site. Choose another.");
    }
    None
}

impl PageInput {
    /// Trims, keeps offered languages only, and checks every field. Errors
    /// are keyed like the form: `slug`, `title[en]`, `body[bn]`.
    pub fn validate(self, locales: &Locales) -> AppResult<Self> {
        let mut errors = FieldErrors::new();
        let slug = self.slug.trim().to_ascii_lowercase();
        if let Some(problem) = check_slug(&slug, locales) {
            errors.insert("slug".into(), vec![problem.into()]);
        }
        let title = localized(
            &mut errors,
            "title",
            self.title,
            locales,
            true,
            MAX_TITLE_CHARS,
        );
        let description = localized(
            &mut errors,
            "description",
            self.description,
            locales,
            false,
            MAX_DESCRIPTION_CHARS,
        );
        let body = localized(
            &mut errors,
            "body",
            self.body,
            locales,
            true,
            MAX_BODY_CHARS,
        );
        for (locale, text) in body.iter() {
            if let Err(problem) = check_markdown(text) {
                errors
                    .entry(format!("body[{locale}]"))
                    .or_default()
                    .push(problem);
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        Ok(Self {
            slug,
            title,
            description,
            body,
            published: self.published,
        })
    }
}

fn localized(
    errors: &mut FieldErrors,
    name: &str,
    value: Localized,
    locales: &Locales,
    required: bool,
    max_chars: usize,
) -> Localized {
    value
        .validate(locales, required, max_chars)
        .unwrap_or_else(|problems| {
            for problem in problems {
                let field = problem
                    .locale
                    .map_or_else(|| name.to_owned(), |locale| format!("{name}[{locale}]"));
                errors.entry(field).or_default().push(problem.message);
            }
            Localized::new()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PageInput {
        PageInput {
            slug: " About-Us ".into(),
            title: Localized::new()
                .with("en", "About us")
                .with("bn", "আমাদের কথা"),
            description: Localized::new(),
            body: Localized::new().with("en", "## Who we are\n\nA small team."),
            published: true,
        }
    }

    fn errors(result: AppResult<PageInput>) -> FieldErrors {
        match result {
            Err(AppError::Validation(fields)) => fields,
            other => panic!("expected validation errors, got {other:?}"),
        }
    }

    #[test]
    fn a_valid_page_is_trimmed_and_lower_cased() {
        let page = input().validate(&Locales::default()).unwrap();

        assert_eq!(page.slug, "about-us");
        assert_eq!(page.title.exact("bn"), Some("আমাদের কথা"));
    }

    #[test]
    fn slugs_must_be_simple_and_free() {
        let locales = Locales::default();
        for bad in ["", "About Us", "a--b", "-a", "a-", "a_b", "über", "a/b"] {
            assert!(check_slug(bad, &locales).is_some(), "{bad:?} passed");
        }
        for taken in ["admin", "privacy", "terms", "en", "bn"] {
            assert_eq!(
                check_slug(taken, &locales),
                Some("This address is used by the site. Choose another."),
                "{taken}"
            );
        }
        assert_eq!(
            check_slug(&"a".repeat(61), &locales),
            Some("Use at most 60 characters.")
        );
        assert_eq!(check_slug("faq-2026", &locales), None);
    }

    #[test]
    fn the_default_language_is_required_and_markdown_is_checked() {
        let fields = errors(
            PageInput {
                slug: "about".into(),
                title: Localized::new().with("bn", "শুধু বাংলা"),
                body: Localized::new()
                    .with("en", "fine")
                    .with("bn", "<script>x</script>"),
                ..input()
            }
            .validate(&Locales::default()),
        );

        assert_eq!(fields["title[en]"], ["Enter the English text."]);
        assert_eq!(
            fields["body[bn]"],
            ["Line 1: HTML is not allowed; use Markdown."]
        );
    }

    #[test]
    fn lengths_are_limited() {
        let fields = errors(
            PageInput {
                title: Localized::new().with("en", &"t".repeat(MAX_TITLE_CHARS + 1)),
                description: Localized::new().with("en", &"d".repeat(MAX_DESCRIPTION_CHARS + 1)),
                ..input()
            }
            .validate(&Locales::default()),
        );

        assert_eq!(fields["title[en]"], ["Use at most 120 characters."]);
        assert_eq!(fields["description[en]"], ["Use at most 200 characters."]);
    }
}
