use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Who may read a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// Anyone with the URL (`/files/public/...`), cached forever. For images
    /// shown in the app and on the website.
    Public,
    /// Only through a signed URL that expires (`?expires=&sig=`). For
    /// documents, exports and backups.
    Private,
}

impl Visibility {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Private => "private",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "public" => Some(Self::Public),
            "private" => Some(Self::Private),
            _ => None,
        }
    }
}

/// A file type the template accepts. Detected from the file's first bytes,
/// never from its name or the browser's `Content-Type`, which a client controls.
///
/// SVG is deliberately missing: it can carry scripts. Convert logos to PNG or
/// WebP before uploading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Png,
    Jpeg,
    Webp,
    Gif,
    Pdf,
}

impl FileKind {
    #[must_use]
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
            Self::Pdf => "application/pdf",
        }
    }

    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Pdf => "pdf",
        }
    }

    /// For error messages: "PNG, JPEG or WebP".
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Gif => "GIF",
            Self::Pdf => "PDF",
        }
    }

    #[must_use]
    pub fn is_image(self) -> bool {
        !matches!(self, Self::Pdf)
    }

    /// Recognises the type from the magic bytes at the start of the file.
    #[must_use]
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if bytes.starts_with(b"%PDF-") {
            Some(Self::Pdf)
        } else {
            None
        }
    }
}

/// Width and height in pixels, read from the image header without decoding
/// the image. `None` when the header is missing or damaged.
#[must_use]
pub fn image_size(kind: FileKind, bytes: &[u8]) -> Option<(u32, u32)> {
    let le16 = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let be32 = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let le24 = |at: usize| {
        let b = bytes.get(at..at + 3)?;
        Some(u32::from(b[0]) | (u32::from(b[1]) << 8) | (u32::from(b[2]) << 16))
    };

    let size = match kind {
        FileKind::Png => {
            // Signature (8), IHDR length (4) and type (4), then width, height.
            (bytes.get(12..16)? == b"IHDR").then_some(())?;
            (be32(16)?, be32(20)?)
        }
        FileKind::Gif => (u32::from(le16(6)?), u32::from(le16(8)?)),
        FileKind::Webp => match bytes.get(12..16)? {
            // Lossy: a 3-byte frame tag and the start code 9d 01 2a first.
            b"VP8 " => {
                (bytes.get(23..26)? == [0x9d, 0x01, 0x2a]).then_some(())?;
                (u32::from(le16(26)? & 0x3fff), u32::from(le16(28)? & 0x3fff))
            }
            // Lossless: signature 0x2f, then 14 bits each for width-1, height-1.
            b"VP8L" => {
                (*bytes.get(20)? == 0x2f).then_some(())?;
                let bits = u32::from_le_bytes(bytes.get(21..25)?.try_into().ok()?);
                ((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
            }
            // Extended: 24 bits each for width-1 and height-1 after the flags.
            b"VP8X" => (le24(24)? + 1, le24(27)? + 1),
            _ => return None,
        },
        FileKind::Jpeg => jpeg_size(bytes)?,
        FileKind::Pdf => return None,
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}

/// Walks the JPEG segments to the first start-of-frame marker.
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            // Fill bytes before a marker.
            0xFF => at += 1,
            // Markers without a length.
            0x01 | 0xD0..=0xD7 => at += 2,
            // Start of frame (except DHT, JPG and DAC, which share the range).
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                let height = u16::from_be_bytes(bytes.get(at + 5..at + 7)?.try_into().ok()?);
                let width = u16::from_be_bytes(bytes.get(at + 7..at + 9)?.try_into().ok()?);
                return Some((u32::from(width), u32::from(height)));
            }
            // End of image or start of scan before any frame header.
            0xD9 | 0xDA => return None,
            _ => {
                let length = u16::from_be_bytes(bytes.get(at + 2..at + 4)?.try_into().ok()?);
                at += 2 + usize::from(length);
            }
        }
    }
}

/// What an upload may be. Each use (avatar, media, document) picks one.
#[derive(Debug, Clone, Copy)]
pub struct UploadPolicy {
    pub allowed: &'static [FileKind],
    pub max_bytes: usize,
    /// The longest side of an image, in pixels.
    pub max_side: u32,
    /// The pixel count limit (width × height), against huge images that would
    /// exhaust memory when a feature later resizes them.
    pub max_pixels: u64,
}

const MB: usize = 1024 * 1024;

impl UploadPolicy {
    /// Pictures for pages, notices, banners and pushes.
    pub const IMAGES: Self = Self {
        allowed: &[FileKind::Png, FileKind::Jpeg, FileKind::Webp, FileKind::Gif],
        max_bytes: 10 * MB,
        max_side: 8000,
        max_pixels: 40_000_000,
    };

    /// Pictures of a screen sent with feedback; long ones are scrolled.
    pub const SCREENSHOT: Self = Self {
        allowed: &[FileKind::Png, FileKind::Jpeg, FileKind::Webp],
        max_bytes: 5 * MB,
        max_side: 8000,
        max_pixels: 40_000_000,
    };

    /// Profile photos.
    pub const AVATAR: Self = Self {
        allowed: &[FileKind::Png, FileKind::Jpeg, FileKind::Webp],
        max_bytes: 5 * MB,
        max_side: 4096,
        max_pixels: 16_000_000,
    };

    /// Attachments: PDF or a picture (feedback screenshots, documents).
    pub const DOCUMENTS: Self = Self {
        allowed: &[FileKind::Pdf, FileKind::Png, FileKind::Jpeg, FileKind::Webp],
        max_bytes: 20 * MB,
        max_side: 8000,
        max_pixels: 40_000_000,
    };

    /// "PNG, JPEG or WebP".
    #[must_use]
    pub fn allowed_labels(&self) -> String {
        let labels: Vec<&str> = self.allowed.iter().map(|kind| kind.label()).collect();
        match labels.split_last() {
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
            None => String::new(),
        }
    }

    /// For the `accept` attribute of a file input.
    #[must_use]
    pub fn accept(&self) -> String {
        let types: Vec<&str> = self
            .allowed
            .iter()
            .map(|kind| kind.content_type())
            .collect();
        types.join(",")
    }

    /// Checks the bytes. Returns the type and, for images, the size.
    pub fn check(&self, bytes: &[u8]) -> Result<(FileKind, Option<(u32, u32)>), String> {
        if bytes.is_empty() {
            return Err("Choose a file.".into());
        }
        if bytes.len() > self.max_bytes {
            return Err(format!(
                "The file is too large. The limit is {} MB.",
                self.max_bytes / MB
            ));
        }
        let kind = FileKind::sniff(bytes)
            .filter(|kind| self.allowed.contains(kind))
            .ok_or_else(|| format!("Upload a {} file.", self.allowed_labels()))?;
        if !kind.is_image() {
            return Ok((kind, None));
        }
        let (width, height) =
            image_size(kind, bytes).ok_or("The image could not be read. It may be damaged.")?;
        if width > self.max_side
            || height > self.max_side
            || u64::from(width) * u64::from(height) > self.max_pixels
        {
            return Err(format!(
                "The image is too large ({width} × {height}). The limit is {} pixels per side.",
                self.max_side
            ));
        }
        Ok((kind, Some((width, height))))
    }
}

/// Who uploaded a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uploader {
    Admin(Uuid),
    AppUser(Uuid),
    /// Created by the system (backups, exports).
    System,
}

/// A stored file's record. The bytes live in [`super::FileStorage`] under `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    pub id: Uuid,
    /// `<visibility>/<yyyy>/<mm>/<id>.<ext>`: unique, never reused, so public
    /// URLs can be cached forever.
    pub key: String,
    pub visibility: Visibility,
    pub content_type: String,
    /// The name it had on the uploader's device, cleaned up. Shown in lists
    /// and used for downloads; never used as a path.
    pub original_name: String,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// Hex SHA-256 of the content, to spot duplicates.
    pub sha256: String,
    pub uploaded_by: Uploader,
    pub created_at: DateTime<Utc>,
}

/// Longest original name kept.
pub const MAX_NAME_CHARS: usize = 200;

/// Keeps the last path part of a client-supplied file name and removes
/// control characters and quotes, so it is safe in headers and HTML.
#[must_use]
pub fn clean_file_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '\'' | '<' | '>' | '`'))
        .take(MAX_NAME_CHARS)
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim();
    if cleaned.is_empty() {
        "file".to_owned()
    } else {
        cleaned.to_owned()
    }
}

/// Where public files are served: `/files/public/<yyyy>/<mm>/<id>.<ext>`.
pub const PUBLIC_FILES_PREFIX: &str = "/files/";

/// Whether `path` is a public image served by this site, such as
/// `/files/public/2026/12/<id>.png`: what the media library hands out. Such
/// paths are stored as they are (so content survives a domain change) and
/// made absolute where an app needs a full URL.
#[must_use]
pub fn is_library_path(path: &str) -> bool {
    path.strip_prefix(PUBLIC_FILES_PREFIX).is_some_and(|key| {
        key.starts_with("public/")
            && is_valid_key(key)
            // Valid keys have lower-case extensions; documents aren't images.
            && key.rsplit_once('.').is_some_and(|(_, extension)| extension != "pdf")
    })
}

/// Whether `key` has the shape the service creates. Checked before any
/// storage call, so a URL can never reach outside the files area.
#[must_use]
pub fn is_valid_key(key: &str) -> bool {
    let parts: Vec<&str> = key.split('/').collect();
    let [visibility, year, month, name] = parts.as_slice() else {
        return false;
    };
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    Visibility::parse(visibility).is_some()
        && year.len() == 4
        && year.chars().all(|c| c.is_ascii_digit())
        && month.len() == 2
        && month.chars().all(|c| c.is_ascii_digit())
        && Uuid::parse_str(stem).is_ok()
        && ["png", "jpg", "webp", "gif", "pdf"].contains(&extension)
}

#[cfg(test)]
pub(crate) mod samples {
    //! The smallest headers each detector accepts.

    pub fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes.extend([8, 6, 0, 0, 0]);
        bytes
    }

    pub fn gif(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = b"GIF89a".to_vec();
        bytes.extend(width.to_le_bytes());
        bytes.extend(height.to_le_bytes());
        bytes
    }

    pub fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8];
        // An APP0 segment to skip, then a baseline frame header.
        bytes.extend([0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00]);
        bytes.extend([0xFF, 0xC0, 0x00, 0x11, 0x08]);
        bytes.extend(height.to_be_bytes());
        bytes.extend(width.to_be_bytes());
        bytes.extend([0x03]);
        bytes
    }

    pub fn webp_lossy(width: u16, height: u16) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0".to_vec();
        bytes.extend([0, 0, 0, 0x9d, 0x01, 0x2a]);
        bytes.extend(width.to_le_bytes());
        bytes.extend(height.to_le_bytes());
        bytes
    }

    pub fn webp_lossless(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f".to_vec();
        let bits = (width - 1) | ((height - 1) << 14);
        bytes.extend(bits.to_le_bytes());
        bytes
    }

    pub fn webp_extended(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0".to_vec();
        bytes.extend(&(width - 1).to_le_bytes()[..3]);
        bytes.extend(&(height - 1).to_le_bytes()[..3]);
        bytes
    }

    pub fn pdf() -> Vec<u8> {
        b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::{samples::*, *};

    #[test]
    fn types_come_from_the_content_not_the_name() {
        assert_eq!(FileKind::sniff(&png(1, 1)), Some(FileKind::Png));
        assert_eq!(FileKind::sniff(&jpeg(1, 1)), Some(FileKind::Jpeg));
        assert_eq!(FileKind::sniff(&webp_lossy(1, 1)), Some(FileKind::Webp));
        assert_eq!(FileKind::sniff(&gif(1, 1)), Some(FileKind::Gif));
        assert_eq!(FileKind::sniff(&pdf()), Some(FileKind::Pdf));
        assert_eq!(FileKind::sniff(b"<svg onload=alert(1)>"), None);
        assert_eq!(FileKind::sniff(b"<html>"), None);
    }

    #[test]
    fn image_sizes_are_read_from_the_header() {
        assert_eq!(image_size(FileKind::Png, &png(640, 480)), Some((640, 480)));
        assert_eq!(image_size(FileKind::Gif, &gif(32, 16)), Some((32, 16)));
        assert_eq!(
            image_size(FileKind::Jpeg, &jpeg(1920, 1080)),
            Some((1920, 1080))
        );
        assert_eq!(
            image_size(FileKind::Webp, &webp_lossy(300, 200)),
            Some((300, 200))
        );
        assert_eq!(
            image_size(FileKind::Webp, &webp_lossless(512, 256)),
            Some((512, 256))
        );
        assert_eq!(
            image_size(FileKind::Webp, &webp_extended(5000, 3000)),
            Some((5000, 3000))
        );
        assert_eq!(image_size(FileKind::Png, &png(0, 10)), None, "empty image");
        assert_eq!(
            image_size(FileKind::Jpeg, &[0xFF, 0xD8, 0xFF]),
            None,
            "cut short"
        );
    }

    #[test]
    fn the_policy_checks_size_type_and_dimensions() {
        let avatar = UploadPolicy::AVATAR;

        assert_eq!(
            avatar.check(&png(400, 400)),
            Ok((FileKind::Png, Some((400, 400))))
        );
        assert!(avatar.check(&[]).unwrap_err().contains("Choose"));
        assert!(
            avatar
                .check(&gif(10, 10))
                .unwrap_err()
                .contains("PNG, JPEG or WebP")
        );
        assert!(avatar.check(&pdf()).is_err(), "not an image");
        assert!(
            avatar
                .check(&png(5000, 10))
                .unwrap_err()
                .contains("too large")
        );
        assert!(avatar.check(&png(4000, 4001)).is_err(), "pixel count");
        let mut big = png(10, 10);
        big.resize(5 * MB + 1, 0);
        assert!(avatar.check(&big).unwrap_err().contains("5 MB"));
        let mut damaged = png(10, 10);
        damaged[12] = b'X';
        assert!(
            avatar
                .check(&damaged)
                .unwrap_err()
                .contains("could not be read")
        );
        assert_eq!(
            UploadPolicy::DOCUMENTS.check(&pdf()),
            Ok((FileKind::Pdf, None))
        );
    }

    #[test]
    fn names_are_cleaned_and_keys_checked() {
        assert_eq!(
            clean_file_name("C:\\Users\\me\\Photo \"1\".png"),
            "Photo 1.png"
        );
        assert_eq!(clean_file_name("../../etc/passwd"), "passwd");
        assert_eq!(clean_file_name("..."), "file");
        assert_eq!(clean_file_name("a\r\nb.pdf"), "ab.pdf");

        let id = Uuid::now_v7();
        assert!(is_valid_key(&format!("public/2026/12/{id}.png")));
        assert!(!is_valid_key(&format!("public/2026/12/../{id}.png")));
        assert!(!is_valid_key(&format!("other/2026/12/{id}.png")));
        assert!(!is_valid_key(&format!("public/2026/12/{id}.svg")));
        assert!(!is_valid_key("public/2026/12/x.png"));
    }
}
