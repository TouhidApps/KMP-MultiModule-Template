//! Value objects and ports used by more than one feature.

mod actor;
mod email;
mod mail;
mod secrets;

pub use actor::{Actor, Permission, PermissionGroup, PermissionInfo, PermissionSet};
pub use email::Email;
pub use mail::{Mailer, OutgoingEmail};
pub use secrets::{SecretGenerator, hashes_match, sha256};
