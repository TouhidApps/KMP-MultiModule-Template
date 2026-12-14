//! `POST /jobs/{job_id}/retry` and `/cancel`.

use topcoat::{
    Result,
    context::Cx,
    router::{module_param, response::Response, route},
};
use uuid::Uuid;

use super::action_outcome;
use crate::{auth::signed_in, state::state};

module_param!(pub job_id: Uuid else not_found);

/// Runs a failed or cancelled job again, with fresh attempts.
#[route(POST "./retry")]
pub async fn retry(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let result = state(cx).jobs.retry(&actor, *job_id(cx)?).await;
    action_outcome(cx, result).await
}

/// Cancels a job that has not started.
#[route(POST "./cancel")]
pub async fn cancel(cx: &Cx) -> Result<Response> {
    let actor = signed_in(cx).actor();
    let result = state(cx).jobs.cancel(&actor, *job_id(cx)?).await;
    action_outcome(cx, result).await
}
