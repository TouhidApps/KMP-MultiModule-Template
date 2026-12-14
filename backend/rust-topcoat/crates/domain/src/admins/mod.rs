//! Managing admin accounts: approving registrations, disabling and enabling,
//! and changing an admin's role.

pub mod permissions;
mod service;

pub use service::AdminsService;
