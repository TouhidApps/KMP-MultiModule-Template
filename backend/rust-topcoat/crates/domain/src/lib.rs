//! Business rules, one module per feature.
//!
//! Each feature has the same shape:
//!
//! - `model.rs`: entities, value objects and inputs.
//! - `repository.rs`: storage *traits*. The SQL lives in `app-infrastructure`.
//! - `service.rs`: use cases. They receive their dependencies through the
//!   constructor and are unit tested with the in-memory fakes in [`testing`].
//!
//! Nothing here knows about HTTP, HTML or a database driver.

pub mod access;
pub mod admins;
pub mod app_analytics;
pub mod app_errors;
pub mod app_status;
pub mod audit;
pub mod auth;
pub mod backups;
pub mod banners;
pub mod captcha;
pub mod devices;
pub mod emails;
pub mod faqs;
pub mod features;
pub mod feedback;
pub mod files;
pub mod jobs;
pub mod landing;
pub mod legal;
pub mod login_analytics;
pub mod media;
pub mod notices;
pub mod outgoing_calls;
pub mod pages;
pub mod push;
pub mod rate_limits;
pub mod registry;
pub mod server_errors;
pub mod settings;
pub mod shared;
pub mod system_health;
pub mod users;
pub mod web_analytics;

#[cfg(any(test, feature = "testing"))]
pub mod testing;
