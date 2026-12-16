//! Copies of the whole database, made by a job every night and on request.
//!
//! - [`BackupStore`] makes a copy with `pg_dump` and keeps it next to the
//!   uploaded files, under `backups/`. `/files/…` never serves that folder.
//! - Old copies are deleted after the "Keep backups for" setting, but **never
//!   the newest one that worked**.
//! - A copy holds everything, password hashes included, so only the Owner can
//!   download one. Restoring is done by hand (`docs/features/backups.md`).

mod jobs;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use jobs::{BACKUPS_CREATE, CreateBackup};
pub use model::{Backup, BackupState};
pub use repository::{BackupRepository, BackupStore};
pub use service::{BackupsService, PART_BYTES};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "backups",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[BACKUPS_CREATE],
    schedules: jobs::SCHEDULES,
};
