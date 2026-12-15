//! `/api/v1/push/*`: what the app reports about the pushes it got.
//!
//! - `push/events.rs`: received, opened and list-opened events, for the
//!   stats on the admin push page.
//!
//! Docs: `docs/features/push.md`.

pub mod events;
