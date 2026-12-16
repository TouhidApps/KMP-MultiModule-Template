use std::sync::Arc;

use async_trait::async_trait;

use super::service::ServerErrorsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const SERVER_ERRORS_CLEANUP: JobDef = JobDef {
    kind: "server_errors.cleanup",
    label: "Delete server errors that no longer happen",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: SERVER_ERRORS_CLEANUP.kind,
    cron: "45 3 * * *",
}];

pub struct CleanupServerErrors(pub Arc<ServerErrorsService>);

#[async_trait]
impl JobHandler for CleanupServerErrors {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
