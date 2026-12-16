//! `/api/v1/push/*`: what the app reports about the pushes it got,
//! and the list of them.
//!
//! - `push/events.rs`: received, opened and list-opened events, for the
//!   stats on the admin push page.
//! - `push/inbox.rs`: the app's notification list, unread count, mark read.
//!
//! Docs: `docs/features/push.md`.

pub mod events;
pub mod inbox;
