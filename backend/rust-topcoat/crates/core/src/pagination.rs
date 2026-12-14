//! Cursor (keyset) pagination, shared by every list in the admin panel and API.
//!
//! Lists are ordered by `(created_at DESC, id DESC)`. The cursor is the
//! position of the last row of the previous page, encoded as an opaque
//! URL-safe string. `OFFSET` is never used, so deep pages stay fast.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::AppError;

pub const DEFAULT_LIMIT: u32 = 30;
pub const MAX_LIMIT: u32 = 100;

/// The position after which the next page starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

impl Cursor {
    #[must_use]
    pub fn encode(&self) -> String {
        let raw = format!("{}|{}", self.created_at.timestamp_micros(), self.id);
        URL_SAFE_NO_PAD.encode(raw)
    }

    pub fn decode(value: &str) -> Result<Self, AppError> {
        let invalid = || AppError::field("cursor", "The cursor is invalid.");

        let bytes = URL_SAFE_NO_PAD.decode(value).map_err(|_| invalid())?;
        let raw = String::from_utf8(bytes).map_err(|_| invalid())?;
        let (micros, id) = raw.split_once('|').ok_or_else(invalid)?;

        let micros: i64 = micros.parse().map_err(|_| invalid())?;
        Ok(Self {
            created_at: DateTime::from_timestamp_micros(micros).ok_or_else(invalid)?,
            id: id.parse().map_err(|_| invalid())?,
        })
    }
}

/// A validated request for one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRequest {
    pub limit: u32,
    pub after: Option<Cursor>,
}

impl PageRequest {
    /// Builds a request from raw query values. The limit is clamped to
    /// `1..=MAX_LIMIT`; a malformed cursor is a validation error.
    pub fn from_query(limit: Option<u32>, cursor: Option<&str>) -> Result<Self, AppError> {
        let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let after = cursor
            .filter(|value| !value.is_empty())
            .map(Cursor::decode)
            .transpose()?;
        Ok(Self { limit, after })
    }

    #[must_use]
    pub fn first(limit: u32) -> Self {
        Self {
            limit: limit.clamp(1, MAX_LIMIT),
            after: None,
        }
    }

    /// Rows to fetch: one extra row tells whether another page exists.
    #[must_use]
    pub fn fetch_size(&self) -> i64 {
        i64::from(self.limit) + 1
    }
}

impl Default for PageRequest {
    fn default() -> Self {
        Self::first(DEFAULT_LIMIT)
    }
}

/// One page of results plus the cursor for the next page (`None` on the last page).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

/// Something that has a position in a `(created_at DESC, id DESC)` list.
pub trait Keyed {
    fn cursor(&self) -> Cursor;
}

impl<T: Keyed> Page<T> {
    /// Builds a page from up to `request.fetch_size()` rows.
    #[must_use]
    pub fn from_rows(mut rows: Vec<T>, request: &PageRequest) -> Self {
        let limit = request.limit as usize;
        let has_more = rows.len() > limit;
        rows.truncate(limit);
        let next_cursor = if has_more {
            rows.last().map(|row| row.cursor().encode())
        } else {
            None
        };
        Self {
            items: rows,
            next_cursor,
        }
    }
}

impl<T> Page<T> {
    #[must_use]
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Page<U> {
        Page {
            items: self.items.into_iter().map(f).collect(),
            next_cursor: self.next_cursor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct Row(Cursor);

    impl Keyed for Row {
        fn cursor(&self) -> Cursor {
            self.0
        }
    }

    fn cursor(seconds: i64) -> Cursor {
        Cursor {
            created_at: DateTime::from_timestamp(seconds, 123_000).unwrap(),
            id: Uuid::from_u128(seconds.unsigned_abs().into()),
        }
    }

    #[test]
    fn cursor_round_trips() {
        let original = cursor(1_700_000_000);
        assert_eq!(Cursor::decode(&original.encode()).unwrap(), original);
    }

    #[test]
    fn malformed_cursor_is_a_validation_error() {
        for value in ["not base64!", "bm9waXBl", "MTIzfG5vdC1hLXV1aWQ"] {
            let error = Cursor::decode(value).unwrap_err();
            assert_eq!(error.code(), "validation_error", "input {value}");
        }
    }

    #[test]
    fn limit_is_defaulted_and_clamped() {
        assert_eq!(
            PageRequest::from_query(None, None).unwrap().limit,
            DEFAULT_LIMIT
        );
        assert_eq!(PageRequest::from_query(Some(0), None).unwrap().limit, 1);
        assert_eq!(
            PageRequest::from_query(Some(5_000), None).unwrap().limit,
            MAX_LIMIT
        );
    }

    #[test]
    fn empty_cursor_means_first_page() {
        assert_eq!(PageRequest::from_query(None, Some("")).unwrap().after, None);
    }

    #[test]
    fn page_with_an_extra_row_has_a_next_cursor() {
        let request = PageRequest::first(2);
        let page = Page::from_rows(
            vec![Row(cursor(3)), Row(cursor(2)), Row(cursor(1))],
            &request,
        );

        assert_eq!(page.items.len(), 2);
        assert_eq!(page.next_cursor, Some(cursor(2).encode()));
    }

    #[test]
    fn last_page_has_no_next_cursor() {
        let request = PageRequest::first(2);
        let page = Page::from_rows(vec![Row(cursor(2)), Row(cursor(1))], &request);

        assert_eq!(page.items.len(), 2);
        assert_eq!(page.next_cursor, None);
    }
}
