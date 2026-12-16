# Files (uploads and storage)

Status: **done** (roadmap step 0.6). Backend: `backend/rust-topcoat`.

## What it does

One service stores every uploaded file: images for pages, notices, banners and
pushes, profile photos, feedback screenshots, documents and backups. It checks
what a file really is, keeps the bytes in a folder or an S3-compatible bucket,
records each file in the `files` table and hands out URLs, signed and
short-lived for private files.

It is a shared service, not a sidebar module. Features call it with their own
upload policy; the [media library](media.md) (2.5) adds the admin page for
images.

## Rules

- **The type comes from the content.** The first bytes decide (PNG, JPEG, WebP,
  GIF, PDF); the file name and the browser's `Content-Type` are ignored. **SVG
  is not accepted**: it can contain scripts.
- **Images are measured without decoding**: width and height come from the
  header, so a huge image is refused before anything allocates memory for it.
- **Policies** (`UploadPolicy`):

  | Policy | Types | Max size | Max side | Max pixels |
  |---|---|---|---|---|
  | `IMAGES` | PNG, JPEG, WebP, GIF | 10 MB | 8000 px | 40 MP |
  | `AVATAR` | PNG, JPEG, WebP | 5 MB | 4096 px | 16 MP |
  | `SCREENSHOT` | PNG, JPEG, WebP | 5 MB | 8000 px | 40 MP |
  | `DOCUMENTS` | PDF, PNG, JPEG, WebP | 20 MB | 8000 px | 40 MP |

  A refused file is a field error on the form field the feature names, with a
  message such as "Upload a PNG, JPEG or WebP file." or "The file is too large.
  The limit is 5 MB."
- **Keys** are `<public|private>/<yyyy>/<mm>/<uuid>.<ext>`. They are made by
  the server, never from the file name, and checked (`is_valid_key`) before any
  storage call, so a URL cannot reach outside the files area.
- **Original names** are cleaned (last path part only, no control characters or
  quotes, at most 200 characters) and used only for display and downloads.
- **Public files** (`/files/public/...`) are cached for a year: a key never
  gets new content. Replacing an image means uploading a new file.
- **Private files** open only with `?expires=&sig=` from `FilesService::url`:
  an HMAC-SHA256 of the key and expiry with `FILES_SIGNING_KEY`, valid for
  `SIGNED_URL_MINUTES` (15). Make the URL when rendering the page; never store
  it. A missing, wrong or expired signature answers `404`, like a missing file.
- **Response headers** stop a file from acting as a page: the stored type,
  `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'`,
  and `Content-Disposition: inline` with the name in ASCII and UTF-8.
- If saving the record fails after the bytes were stored, the bytes are deleted.
  Deleting a file removes the record, then the bytes.

## Using it in a feature

```rust
use app_domain::files::{Upload, UploadPolicy, Uploader, Visibility};

let file = files
    .upload(
        Uploader::Admin(actor.admin_id),
        Upload { original_name, bytes, visibility: Visibility::Public },
        &UploadPolicy::IMAGES,
        "image",                        // the form field that shows the error
    )
    .await?;
// Store file.id in the feature's table (a `file_id UUID REFERENCES files`).
let src = files.url(&file);            // /files/public/2026/12/<id>.png
```

Read multipart forms with Topcoat's `multipart` feature
(`topcoat::router::content::multipart::Multipart`), and raise the body limit on
the upload route to the policy's `max_bytes`. For a file input, use
`accept=(policy.accept())`.

## Configuration

| Key | Default | Meaning |
|---|---|---|
| `FILES_STORAGE` | `local` | `local` or `s3` |
| `FILES_DIR` | `./data/files` | Folder for `local` (created at start) |
| `S3_ENDPOINT` | empty | Empty for AWS; the service URL for R2, Spaces, MinIO, SeaweedFS |
| `S3_BUCKET` | required for `s3` | Bucket name |
| `S3_REGION` | `us-east-1` | Region (`auto` for Cloudflare R2) |
| `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY` | required for `s3` | Credentials; the secret is redacted in logs |
| `FILES_SIGNING_KEY` | UAT: a development key; **PROD: required** | At least 32 random characters, the same on every server |

Use `local` with a single server (keep `FILES_DIR` on a persistent volume, and
in backups). Use `s3` when several servers run behind a load balancer.

## Docker

`docker compose up` mounts the `files-data` volume at `/data/files`. To try S3:

```sh
docker compose --profile s3 up -d s3 s3-setup   # SeaweedFS + bucket app-files
```

then set the server's `FILES_STORAGE=s3` and `S3_*` lines (commented in
`docker-compose.yml`). The development credentials are in
`docker/seaweedfs-s3.json`. MinIO no longer publishes container images, so the
template uses SeaweedFS for local S3; production can use any S3-compatible
service.

## Where things are

| Piece | Path |
|---|---|
| Types, detection, policies, names, keys | `crates/domain/src/files/model.rs` |
| Signed URLs | `crates/domain/src/files/signing.rs` |
| Service | `crates/domain/src/files/service.rs` |
| Storage (folder or S3) | `crates/infrastructure/src/storage.rs` |
| Table | `migrations/20260101000008_create_files.sql`, `crates/infrastructure/src/postgres/files.rs` |
| Serving | `crates/web/src/app/files/key.rs` (`GET /files/{*key}`) |
| Config | `FilesConfig`, `StorageConfig` in `crates/core/src/config.rs` |

## Table

`files (id, key UNIQUE, visibility, content_type, original_name, size_bytes,
width, height, sha256, admin_id → admins, user_id → app_users, created_at)`.
At most one of `admin_id` / `user_id`; neither means the system made it.
`sha256` is indexed to find duplicates.

## Tests

- Domain: detection and image sizes for every type, policies, names, keys,
  signatures, upload/open/delete rules.
- Infrastructure: a local folder round trip; an S3 round trip (ignored, needs
  `--profile s3`); the PostgreSQL record.
- HTTP: `crates/web/tests/files_test.rs` (headers, signatures, expiry, bad keys).
