use std::sync::Arc;

use async_trait::async_trait;

use super::service::BackupsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const BACKUPS_CREATE: JobDef = JobDef {
    kind: "backups.create",
    label: "Back up the database",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: BACKUPS_CREATE.kind,
    cron: "30 2 * * *",
}];

pub struct CreateBackup(pub Arc<BackupsService>);

#[async_trait]
impl JobHandler for CreateBackup {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.create().await
    }
}
