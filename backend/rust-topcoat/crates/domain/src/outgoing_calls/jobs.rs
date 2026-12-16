use std::sync::Arc;

use async_trait::async_trait;

use super::service::OutgoingCallsService;
use crate::jobs::{Job, JobDef, JobFailure, JobHandler, ScheduleDef};

pub const OUTGOING_CALLS_CLEANUP: JobDef = JobDef {
    kind: "outgoing_calls.cleanup",
    label: "Delete old outgoing calls",
    max_attempts: 3,
};

pub(super) const SCHEDULES: &[ScheduleDef] = &[ScheduleDef {
    kind: OUTGOING_CALLS_CLEANUP.kind,
    cron: "55 3 * * *",
}];

pub struct CleanupOutgoingCalls(pub Arc<OutgoingCallsService>);

#[async_trait]
impl JobHandler for CleanupOutgoingCalls {
    async fn run(&self, _job: &Job) -> Result<(), JobFailure> {
        self.0.delete_old().await?;
        Ok(())
    }
}
