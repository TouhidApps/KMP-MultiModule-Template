//! Audit log: an append-only record of every admin action.
//!
//! Other features call [`AuditService::record`] after a change succeeds. This
//! module depends on nothing but `shared`, so any feature may use it.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{AuditAction, AuditEntry, AuditFilter};
pub use repository::AuditRepository;
pub use service::AuditService;
