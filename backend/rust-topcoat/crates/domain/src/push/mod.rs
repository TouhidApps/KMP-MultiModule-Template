//! Push notifications (roadmap 3.1): admins write a push in each language,
//! choose what a tap opens and who gets it, test it on one user's devices,
//! then send it now or at a set time. A background job sends it through FCM
//! and the app reports arrivals and taps for the stats.
//!
//! - [`PushService`]: compose, test, send, schedule, stop, events.
//! - [`SendPushJob`]: the `push.send` job that does the sending.
//! - [`PushTemplateService`]: named messages to start pushes from (3.2).
//! - [`PushSender`]: FCM (infrastructure), or the log in UAT.
//!
//! - [`InboxItem`]: the app's notification list and its read state (3.3).
//!
//! See `docs/features/push.md`.

mod inbox;
mod model;
pub mod permissions;
mod repository;
mod service;
mod template;

pub use inbox::{INBOX_LIMIT, InboxItem, InboxReader, MAX_READ_PER_CALL, unread};
pub use model::{
    Audience, AudienceUser, DeepLinkScreen, MAX_BODY_CHARS, MAX_EVENTS_PER_CALL, MAX_TEST_DEVICES,
    MAX_TEST_GROUP, MAX_TITLE_CHARS, OutgoingPush, PUSH_PLATFORMS, Push, PushAction, PushCounts,
    PushEvent, PushEventKind, PushFilter, PushInput, PushStats, PushStatus, Recipient, SendResult,
    SenderMode, TestDeviceCounts, TestSendReport, TestTarget, ValidPush,
};
pub use repository::{PushRepository, PushSender};
pub use service::{BATCH_SIZE, EDITED_ELSEWHERE, MAX_PER_RUN, PushService, SEND_JOB, SendPushJob};
pub use template::{
    MAX_TEMPLATE_NAME_CHARS, MAX_TEMPLATES, PushTemplate, PushTemplateRepository,
    PushTemplateService, TemplateInput,
};

pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "push",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[SEND_JOB],
    schedules: &[],
};
