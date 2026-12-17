use app_core::{
    error::{AppError, AppResult, FieldErrors},
    pagination::{Cursor, Keyed},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::files::{PUBLIC_FILES_PREFIX, StoredFile};

pub const MAX_TITLE_CHARS: usize = 120;
/// Alt text describes the picture for screen readers; a sentence or two.
pub const MAX_ALT_CHARS: usize = 250;
/// Files in one upload.
pub const MAX_FILES_PER_UPLOAD: usize = 10;
/// The largest upload request, all files together. Each file also has the
/// image limit of [`crate::files::UploadPolicy::IMAGES`] (10 MB).
pub const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024;

/// One image in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItem {
    /// The stored image: key, type, size, dimensions, hash, uploader.
    pub file: StoredFile,
    /// For admins to find it; starts as the file name.
    pub title: String,
    /// What the picture shows, suggested when the image is used. May be empty.
    pub alt_text: String,
    /// Goes up by one on every save; a save from an older revision is refused.
    pub revision: u32,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

impl MediaItem {
    /// The library id: the file's id.
    #[must_use]
    pub fn id(&self) -> Uuid {
        self.file.id
    }

    /// The address content stores: `/files/public/2026/12/<id>.png`.
    #[must_use]
    pub fn path(&self) -> String {
        format!("{PUBLIC_FILES_PREFIX}{}", self.file.key)
    }

    /// "1200 × 500", or "" when the size is unknown.
    #[must_use]
    pub fn dimensions(&self) -> String {
        match (self.file.width, self.file.height) {
            (Some(width), Some(height)) => format!("{width} × {height}"),
            _ => String::new(),
        }
    }

    /// "PNG", "JPEG", … from the stored type.
    #[must_use]
    pub fn format(&self) -> String {
        self.file
            .content_type
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase()
    }

    /// A Markdown image for pages and FAQs: `![alt](/files/public/…)`.
    #[must_use]
    pub fn markdown(&self) -> String {
        let alt = if self.alt_text.is_empty() {
            &self.title
        } else {
            &self.alt_text
        };
        let alt: String = alt
            .chars()
            .filter(|c| !matches!(c, '[' | ']' | '\n' | '\r'))
            .collect();
        format!("![{alt}]({})", self.path())
    }
}

impl Keyed for MediaItem {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.file.created_at,
            id: self.file.id,
        }
    }
}

/// The library's search box.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaFilter {
    /// Part of the title or the file name, any case.
    pub search: Option<String>,
}

impl MediaFilter {
    /// Whether `item` matches, as the SQL filter does.
    #[must_use]
    pub fn matches(&self, item: &MediaItem) -> bool {
        self.search.as_deref().is_none_or(|search| {
            let search = search.to_lowercase();
            item.title.to_lowercase().contains(&search)
                || item.file.original_name.to_lowercase().contains(&search)
        })
    }
}

/// One image in an upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewImage {
    pub original_name: String,
    pub bytes: Vec<u8>,
}

/// What happened to one file of an upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadResult {
    Added(MediaItem),
    /// The same bytes are already in the library as `existing`: nothing new
    /// was stored. `name` is the uploaded file's name.
    AlreadyInLibrary {
        name: String,
        existing: MediaItem,
    },
    /// Not an accepted image; `problem` says why.
    Refused {
        name: String,
        problem: String,
    },
}

/// Title and alt text, as an admin edits them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaEdit {
    pub title: String,
    pub alt_text: String,
}

impl MediaEdit {
    /// Trimmed; the title is required. Errors are keyed `title`, `alt_text`.
    pub fn validate(self) -> AppResult<Self> {
        let title = self.title.trim().to_owned();
        let alt_text = self.alt_text.trim().to_owned();
        let mut errors = FieldErrors::new();
        if title.is_empty() {
            errors.insert("title".into(), vec!["Enter a title.".into()]);
        } else if title.chars().count() > MAX_TITLE_CHARS {
            errors.insert(
                "title".into(),
                vec![format!("Use at most {MAX_TITLE_CHARS} characters.")],
            );
        }
        if alt_text.chars().count() > MAX_ALT_CHARS {
            errors.insert(
                "alt_text".into(),
                vec![format!("Use at most {MAX_ALT_CHARS} characters.")],
            );
        }
        if errors.is_empty() {
            Ok(Self { title, alt_text })
        } else {
            Err(AppError::Validation(errors))
        }
    }
}

/// A title from a file name: "summer-sale_v2.png" → "summer sale v2".
#[must_use]
pub fn default_title(original_name: &str) -> String {
    let stem = original_name
        .rsplit_once('.')
        .map_or(original_name, |(stem, _)| stem);
    let words: Vec<&str> = stem
        .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    let title: String = words.join(" ").chars().take(MAX_TITLE_CHARS).collect();
    if title.is_empty() {
        "Image".to_owned()
    } else {
        title
    }
}

/// The kind of content that uses an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsedIn {
    Page,
    Faq,
    Legal,
    Notice,
    Banner,
    Landing,
}

impl UsedIn {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Page => "Page",
            Self::Faq => "FAQ",
            Self::Legal => "Privacy or terms",
            Self::Notice => "Notice",
            Self::Banner => "Banner",
            Self::Landing => "Website",
        }
    }
}

/// One place that uses an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaUse {
    pub used_in: UsedIn,
    /// The page, FAQ, legal version, notice or banner; nil for the one
    /// landing page.
    pub id: Uuid,
    /// Its title in the default language.
    pub label: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{Uploader, Visibility};

    fn item(title: &str, alt: &str) -> MediaItem {
        let now = DateTime::from_timestamp(1_767_225_600, 0).unwrap();
        MediaItem {
            file: StoredFile {
                id: Uuid::nil(),
                key: "public/2026/01/00000000-0000-0000-0000-000000000000.png".into(),
                visibility: Visibility::Public,
                content_type: "image/png".into(),
                original_name: "Summer-Sale.png".into(),
                size_bytes: 1_000,
                width: Some(1200),
                height: Some(500),
                sha256: "ab".into(),
                uploaded_by: Uploader::System,
                created_at: now,
            },
            title: title.into(),
            alt_text: alt.into(),
            revision: 1,
            updated_at: now,
            updated_by: None,
        }
    }

    #[test]
    fn paths_markdown_and_details() {
        let banner = item("Summer sale", "");
        assert_eq!(
            banner.path(),
            "/files/public/2026/01/00000000-0000-0000-0000-000000000000.png"
        );
        assert!(crate::files::is_library_path(&banner.path()));
        assert_eq!(
            banner.markdown(),
            "![Summer sale](/files/public/2026/01/00000000-0000-0000-0000-000000000000.png)"
        );
        assert_eq!(
            item("x", "A [red] sign").markdown(),
            "![A red sign](/files/public/2026/01/00000000-0000-0000-0000-000000000000.png)",
            "brackets would end the description"
        );
        assert_eq!(banner.dimensions(), "1200 × 500");
        assert_eq!(banner.format(), "PNG");
    }

    #[test]
    fn titles_come_from_file_names() {
        assert_eq!(default_title("summer-sale_v2.png"), "summer sale v2");
        assert_eq!(default_title("Team photo.jpeg"), "Team photo");
        assert_eq!(default_title(".png"), "Image");
        assert_eq!(default_title("noextension"), "noextension");
    }

    #[test]
    fn the_search_matches_title_or_file_name() {
        let banner = item("Eid offer", "");
        let search = |text: &str| MediaFilter {
            search: Some(text.into()),
        };
        assert!(search("eid").matches(&banner));
        assert!(search("SUMMER").matches(&banner), "the file name");
        assert!(!search("winter").matches(&banner));
        assert!(MediaFilter::default().matches(&banner));
    }

    #[test]
    fn edits_are_trimmed_and_checked() {
        let edit = MediaEdit {
            title: " Logo ".into(),
            alt_text: " The logo ".into(),
        }
        .validate()
        .unwrap();
        assert_eq!(
            (edit.title.as_str(), edit.alt_text.as_str()),
            ("Logo", "The logo")
        );
        let empty = MediaEdit {
            title: " ".into(),
            alt_text: "x".repeat(MAX_ALT_CHARS + 1),
        }
        .validate();
        assert!(
            matches!(empty, Err(AppError::Validation(f)) if f.contains_key("title") && f.contains_key("alt_text"))
        );
    }
}
