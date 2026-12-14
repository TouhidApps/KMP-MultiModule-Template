//! Shared kernel used by every other crate.
//!
//! Everything here is plain Rust: no database, no HTTP and no HTML, so it can
//! be unit tested in isolation and reused by any feature.

pub mod clock;
pub mod config;
pub mod error;
pub mod locale;
pub mod pagination;
