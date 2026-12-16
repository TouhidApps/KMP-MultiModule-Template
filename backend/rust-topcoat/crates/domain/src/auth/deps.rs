use std::sync::Arc;

use app_core::{clock::Clock, config::SiteConfig};

use super::{
    password::PasswordHasher,
    repository::{AdminRepository, OneTimeTokenRepository, SessionRepository},
};
use crate::{
    access::RoleRepository, audit::AuditService, emails::EmailService, shared::SecretGenerator,
};

/// Everything the account services need, built once at startup.
///
/// Every field is an `Arc` (or small), so cloning it for each service is cheap.
#[derive(Clone)]
pub struct AuthDeps {
    pub admins: Arc<dyn AdminRepository>,
    pub roles: Arc<dyn RoleRepository>,
    pub sessions: Arc<dyn SessionRepository>,
    pub tokens: Arc<dyn OneTimeTokenRepository>,
    pub hasher: Arc<dyn PasswordHasher>,
    pub emails: Arc<EmailService>,
    pub secrets: Arc<dyn SecretGenerator>,
    pub audit: Arc<AuditService>,
    pub clock: Arc<dyn Clock>,
    pub site: SiteConfig,
}
