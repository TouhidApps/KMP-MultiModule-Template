//! Implementations of the domain's traits.
//!
//! - [`db`]: connection pool, migrations and health check.
//! - [`postgres`]: one repository per domain feature, plain SQL through `SQLx`.
//! - [`password`]: Argon2id password hashing.
//! - [`secrets`]: random sign-in codes and reset tokens.
//! - [`mail`]: outgoing email (SMTP, or the log in UAT).
//! - [`storage`]: uploaded files in a local folder or an S3-compatible bucket.
//! - [`telemetry`]: structured logging.

pub mod db;
pub mod fcm;
pub mod id_tokens;
pub mod mail;
pub mod password;
pub mod postgres;
pub mod secrets;
pub mod storage;
pub mod telemetry;
