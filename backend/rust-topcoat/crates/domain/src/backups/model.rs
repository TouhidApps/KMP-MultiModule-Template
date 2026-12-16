use app_core::pagination::{Cursor, Keyed};
use chrono::{DateTime, Datelike, Utc};
use uuid::Uuid;

/// How a backup went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupState {
    Running,
    Done {
        finished_at: DateTime<Utc>,
        size_bytes: u64,
    },
    Failed {
        finished_at: DateTime<Utc>,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub id: Uuid,
    /// Where the copy is in the file storage.
    pub key: String,
    pub started_at: DateTime<Utc>,
    pub state: BackupState,
}

impl Backup {
    #[must_use]
    pub fn start(now: DateTime<Utc>) -> Self {
        let id = Uuid::now_v7();
        Self {
            id,
            key: format!("backups/{:04}/{:02}/{id}.dump", now.year(), now.month()),
            started_at: now,
            state: BackupState::Running,
        }
    }

    /// The name for a download: `backup-2026-12-17-0230.dump`.
    #[must_use]
    pub fn file_name(&self) -> String {
        format!("backup-{}.dump", self.started_at.format("%Y-%m-%d-%H%M"))
    }
}

impl Keyed for Backup {
    fn cursor(&self) -> Cursor {
        Cursor {
            created_at: self.started_at,
            id: self.id,
        }
    }
}
