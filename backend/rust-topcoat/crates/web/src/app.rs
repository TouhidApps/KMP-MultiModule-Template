//! File-based routes. Each module adds one URL segment (kebab-cased); modules
//! starting with `_` are groups that share a layout but add no segment.
//!
//! ```text
//! app.rs                      (root, no page)
//! ├── health.rs               GET  /health
//! ├── files/key.rs            GET  /files/{*key}           uploaded files (signed URL when private)
//! ├── api.rs                  layer: rate limits of every /api call
//! ├── api/v1/app/status.rs    GET  /api/v1/app/status      JSON for the KMP app
//! ├── api/v1/notices.rs      GET  /api/v1/notices         live notices for the app
//! ├── api/v1/banners.rs      GET  /api/v1/banners         live banners for the app
//! │   └── banner_id.rs        POST /api/v1/banners/{banner_id}/clicks
//! ├── api/v1/app_events.rs   POST /api/v1/app-events      screens, clicks and events of the app
//! ├── api/v1/app_errors.rs   POST /api/v1/app-errors      errors and crashes of the app
//! ├── api/v1/feedback.rs     POST /api/v1/feedback        multipart: text and screenshot
//! ├── api/v1/push/events.rs  POST /api/v1/push/events     pushes received and opened
//! ├── api/v1/push/inbox.rs   GET  /api/v1/push/inbox, ./unread, POST ./read, ./read-all
//! ├── _site.rs                GET  / and the other public pages (see there)
//! │   └── go/store.rs         GET  /go/{store}             counted link to an app store
//! ├── auth/login.rs           GET  /auth/login, POST /auth/login     password sign-in
//! ├── auth/captcha.rs         GET  /auth/captcha   htmx fragment
//! ├── auth/email_code.rs      GET  /auth/email-code, POST ./send, ./verify   code by email
//! ├── auth/forgot_password.rs GET  /auth/forgot-password, POST       emails a reset link
//! ├── auth/reset_password.rs  GET  /auth/reset-password?token=, POST
//! ├── auth/register.rs        GET  /auth/register, POST              request access
//! ├── auth/logout.rs          POST /auth/logout
//! ├── _site.rs                public site (no segment, no JavaScript, indexable)
//! │   ├── (home)              GET  /                        landing page
//! │   ├── privacy.rs          GET  /privacy                 version in effect (or template)
//! │   │   └── v/version.rs    GET  /privacy/v/{version}
//! │   ├── terms.rs            GET  /terms
//! │   │   └── v/version.rs    GET  /terms/v/{version}
//! │   ├── faq.rs              GET  /faq                     every shown FAQ
//! │   ├── contact.rs          GET  /contact, POST           contact form → feedback
//! │   ├── lang_or_slug.rs     GET  /{slug}, /{language}/{slug}   published pages
//! │   └── robots, sitemap     GET  /robots.txt, /sitemap.xml  (registered in lib.rs)
//! └── admin.rs                signed-in: auth layer + admin layout
//!     ├── (dashboard)         GET  /admin
//!     ├── users.rs            GET  /admin/users
//!     │   ├── rows.rs         GET  /admin/users/rows        htmx fragment
//!     │   └── user_id.rs      GET  /admin/users/{user_id}, POST ./suspend, ./reactivate
//!     ├── pages.rs            GET  /admin/pages, POST ./preview
//!     │   ├── new.rs          GET  /admin/pages/new, POST
//!     │   └── page_id.rs      GET  /admin/pages/{page_id}, POST ./save, ./delete
//!     ├── landing.rs          GET  /admin/landing, POST ./save, ./preview, ./move
//!     ├── faqs.rs             GET  /admin/faqs, POST ./preview
//!     │   ├── new.rs          GET  /admin/faqs/new, POST
//!     │   ├── faq_id.rs       GET  /admin/faqs/{faq_id}, POST ./save, ./up, ./down, ./delete
//!     │   ├── import.rs       GET  /admin/faqs/import, POST, ./preview
//!     │   └── export.rs       GET  /admin/faqs/export           CSV
//!     ├── notices.rs          GET  /admin/notices?status=, POST ./preview
//!     │   ├── rows.rs         GET  /admin/notices/rows      htmx fragment
//!     │   ├── new.rs          GET  /admin/notices/new, POST
//!     │   └── notice_id.rs    GET  /admin/notices/{notice_id}, POST ./save, ./end, ./delete
//!     ├── banners.rs          GET  /admin/banners?status=&placement=, POST ./preview
//!     │   ├── rows.rs         GET  /admin/banners/rows      htmx fragment
//!     │   ├── new.rs          GET  /admin/banners/new, POST
//!     │   └── banner_id.rs    GET  /admin/banners/{banner_id}, POST ./save, ./end, ./delete
//!     ├── media.rs            GET  /admin/media?search=, POST ./upload (multipart)
//!     │   ├── rows.rs         GET  /admin/media/rows        htmx fragment
//!     │   ├── picker.rs       GET  /admin/media/picker, ./pick   image field picker
//!     │   └── media_id.rs     GET  /admin/media/{media_id}, POST ./save, ./delete
//!     ├── push.rs             GET  /admin/push?status=, POST ./preview, ./audience
//!     │   ├── rows.rs         GET  /admin/push/rows         htmx fragment
//!     │   ├── new.rs          GET  /admin/push/new?template=, POST    a draft
//!     │   ├── templates.rs    GET  /admin/push/templates?q=
//!     │   │   ├── new.rs      GET  /admin/push/templates/new, POST
//!     │   │   └── template_id.rs GET /admin/push/templates/{template_id}, POST ./save, ./delete
//!     │   └── push_id.rs      GET  /admin/push/{push_id}, POST ./save, ./test, ./send, ./unschedule, ./stop, ./duplicate, ./delete, ./template
//!     ├── emails.rs           GET  /admin/emails
//!     │   └── email_key.rs    GET  /admin/emails/{email_key}, POST ./save, ./preview, ./test, ./reset
//!     ├── app_analytics.rs    GET  /admin/app-analytics?days=&platform=
//!     ├── web_analytics.rs    GET  /admin/web-analytics?days=
//!     ├── login_analytics.rs  GET  /admin/login-analytics?who=&days=&result=&q=
//!     │   └── rows.rs         GET  /admin/login-analytics/rows   htmx fragment
//!     ├── app_errors.rs       GET  /admin/app-errors?status=&platform=&q=
//!     │   ├── rows.rs         GET  /admin/app-errors/rows   htmx fragment
//!     │   └── error_id.rs     GET  /admin/app-errors/{error_id}, POST ./status, ./delete
//!     ├── server_errors.rs    GET  /admin/server-errors?status=&source=&q=
//!     │   ├── rows.rs         GET  /admin/server-errors/rows   htmx fragment
//!     │   └── error_id.rs     GET  /admin/server-errors/{error_id}, POST ./status, ./delete
//!     ├── outgoing_calls.rs   GET  /admin/outgoing-calls?show=&provider=&q=
//!     │   └── rows.rs         GET  /admin/outgoing-calls/rows   htmx fragment
//!     ├── backups.rs          GET  /admin/backups; POST ./create
//!     │   ├── rows.rs         GET  /admin/backups/rows   htmx fragment
//!     │   └── backup_id.rs    GET  /admin/backups/{backup_id}/download
//!     ├── system_health.rs    GET  /admin/system-health
//!     │   └── services.rs     GET  /admin/system-health/services   htmx fragment
//!     ├── rate_limits.rs      GET  /admin/rate-limits?days=&kind=
//!     │   └── rows.rs         GET  /admin/rate-limits/rows   htmx fragment
//!     ├── feedback.rs         GET  /admin/feedback?status=&category=&q=
//!     │   ├── rows.rs         GET  /admin/feedback/rows     htmx fragment
//!     │   └── feedback_id.rs  GET  /admin/feedback/{feedback_id}, POST ./status, ./notes, ./delete
//!     ├── legal.rs            GET  /admin/legal, POST ./drafts, ./preview
//!     │   └── version_id.rs   GET  /admin/legal/{version_id}, POST ./save, ./publish, ./delete
//!     ├── audit_logs.rs       GET  /admin/audit-logs
//!     │   └── rows.rs         GET  /admin/audit-logs/rows   htmx fragment
//!     ├── app_status.rs       GET  /admin/app-status, POST ./maintenance, ./release-policy
//!     ├── settings.rs         GET  /admin/settings, POST ./save        one form per module
//!     ├── roles.rs            GET  /admin/roles                     needs roles.manage
//!     │   ├── new.rs          GET  /admin/roles/new, POST
//!     │   └── role_id.rs      GET  /admin/roles/{role_id}, POST ./update, ./delete
//!     └── admins.rs           GET  /admin/admins
//!         ├── rows.rs         GET  /admin/admins/rows       htmx fragment
//!         └── admin_id.rs     POST /admin/admins/{admin_id}/approve, ./disable, ./enable
//! ```

pub mod _site;
pub mod admin;
pub mod api;
pub mod auth;
pub mod files;
pub mod health;

use topcoat::router::{RouterBuilder, module_router};

/// Every module-derived handler under this module.
#[must_use]
pub fn routes() -> RouterBuilder {
    module_router!()
}
