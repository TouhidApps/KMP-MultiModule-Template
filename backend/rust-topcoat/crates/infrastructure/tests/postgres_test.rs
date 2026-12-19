//! Repository tests against a real PostgreSQL.
//!
//! Each test gets a fresh database with all migrations applied
//! (`#[sqlx::test]`). They need a server, so they are ignored by default:
//!
//! ```sh
//! DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres \
//!   cargo test -p app-infrastructure -- --include-ignored
//! ```

use app_core::pagination::PageRequest;
use app_domain::{
    access::{BuiltinRole, Role, RoleRepository},
    app_status::{AppStatusRepository, Maintenance, Platform, ReleasePolicy},
    audit::{AuditAction, AuditEntry, AuditFilter, AuditRepository},
    auth::{
        Admin, AdminRepository, AdminSession, AdminStatus, OneTimeToken, OneTimeTokenRepository,
        SessionKey, SessionRepository, TokenPurpose,
    },
    registry::permission_catalog,
    settings::SettingsRepository,
    shared::{Email, PermissionSet},
    users::{UserFilter, UserRepository, UserStatus},
};
use app_infrastructure::postgres::{
    PgAdminRepository, PgAppStatusRepository, PgAuditRepository, PgFeatureRepository,
    PgFileRepository, PgOneTimeTokenRepository, PgRoleRepository, PgSessionRepository,
    PgSettingsRepository, PgUserRepository,
};
use chrono::{Duration, DurationRound, Utc};
use sqlx::PgPool;
use uuid::Uuid;

/// PostgreSQL stores microseconds; trim so round-trips compare equal.
fn now() -> chrono::DateTime<Utc> {
    Utc::now()
        .duration_trunc(Duration::microseconds(1))
        .unwrap()
}

fn admin(email: &str) -> Admin {
    Admin {
        id: Uuid::now_v7(),
        email: Email::parse(email).unwrap(),
        name: "Owner".into(),
        role: BuiltinRole::Owner.seed(&permission_catalog(), now()),
        status: AdminStatus::Active,
        created_at: now(),
    }
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn admin_status_password_and_listing(pool: PgPool) {
    let admins = PgAdminRepository::new(pool.clone());
    let sessions = PgSessionRepository::new(pool);
    let owner = admin("owner@example.com");
    let mut pending = admin("new@example.com");
    pending.status = AdminStatus::Pending;
    pending.created_at = owner.created_at + Duration::seconds(1);
    admins.insert(&owner, "hash").await.unwrap();
    admins.insert(&pending, "hash").await.unwrap();

    assert_eq!(
        admins
            .count_with_status(AdminStatus::Pending)
            .await
            .unwrap(),
        1
    );
    let page = admins.list(&PageRequest::default()).await.unwrap();
    assert_eq!(page.items[0].id, pending.id, "newest first");

    assert!(
        admins
            .set_status(pending.id, AdminStatus::Active)
            .await
            .unwrap()
    );
    assert!(
        admins
            .set_password_hash(owner.id, "new-hash")
            .await
            .unwrap()
    );
    let found = admins
        .find_credentials(&owner.email)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.password_hash, "new-hash");

    let key = SessionKey([5; 32]);
    let session = AdminSession {
        key,
        admin_id: owner.id,
        expires_at: now() + Duration::hours(1),
    };
    sessions.insert(&session).await.unwrap();
    sessions.delete_for_admin(owner.id).await.unwrap();
    assert_eq!(sessions.find(&key).await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn one_time_tokens_are_single_use(pool: PgPool) {
    let admins = PgAdminRepository::new(pool.clone());
    let tokens = PgOneTimeTokenRepository::new(pool);
    let owner = admin("owner@example.com");
    admins.insert(&owner, "hash").await.unwrap();
    let token = OneTimeToken {
        id: Uuid::now_v7(),
        admin_id: owner.id,
        purpose: TokenPurpose::LoginCode,
        hash: [9; 32],
        expires_at: now() + Duration::minutes(10),
        failed_attempts: 0,
    };
    tokens.insert(&token).await.unwrap();

    tokens.record_failed_attempt(token.id).await.unwrap();
    let active = tokens
        .latest_active(owner.id, TokenPurpose::LoginCode, now())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(active.failed_attempts, 1);
    let by_hash = tokens
        .find_active_by_hash(TokenPurpose::LoginCode, &[9; 32], now())
        .await
        .unwrap();
    assert_eq!(by_hash.map(|found| found.id), Some(token.id));

    assert!(tokens.consume(token.id, now()).await.unwrap());
    assert!(
        !tokens.consume(token.id, now()).await.unwrap(),
        "second use loses"
    );
    let none = tokens
        .latest_active(owner.id, TokenPurpose::LoginCode, now())
        .await
        .unwrap();
    assert_eq!(none, None);

    let expired = OneTimeToken {
        id: Uuid::now_v7(),
        expires_at: now() - Duration::minutes(1),
        ..token
    };
    tokens.insert(&expired).await.unwrap();
    assert_eq!(tokens.delete_expired(now()).await.unwrap(), 1);
}

async fn insert_user(pool: &PgPool, email: &str, name: Option<&str>, minutes_ago: i64) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO app_users (id, email, name, created_at) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(email)
        .bind(name)
        .bind(now() - Duration::minutes(minutes_ago))
        .execute(pool)
        .await
        .unwrap();
    id
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn admins_and_sessions_round_trip(pool: PgPool) {
    let admins = PgAdminRepository::new(pool.clone());
    let sessions = PgSessionRepository::new(pool);
    let owner = admin("owner@example.com");

    admins.insert(&owner, "hash").await.unwrap();
    let duplicate = admins
        .insert(&admin("owner@example.com"), "hash")
        .await
        .unwrap_err();
    assert_eq!(duplicate.code(), "conflict");

    let found = admins
        .find_credentials(&owner.email)
        .await
        .unwrap()
        .unwrap();
    // The stored role carries the migration's timestamp, so compare it by id.
    assert_eq!(found.admin.role.id, owner.role.id);
    assert_eq!(found.admin.role.permissions, PermissionSet::All);
    assert_eq!(
        Admin {
            role: owner.role.clone(),
            ..found.admin
        },
        owner
    );
    assert_eq!(found.password_hash, "hash");
    assert_eq!(admins.count().await.unwrap(), 1);

    let session = AdminSession {
        key: SessionKey([1; 32]),
        admin_id: owner.id,
        expires_at: now() + Duration::hours(1),
    };
    sessions.insert(&session).await.unwrap();
    assert_eq!(
        sessions.find(&session.key).await.unwrap(),
        Some(session.clone())
    );

    assert_eq!(
        sessions
            .delete_expired(now() + Duration::hours(2))
            .await
            .unwrap(),
        1
    );
    assert_eq!(sessions.find(&session.key).await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn users_search_filter_and_paginate(pool: PgPool) {
    let users = PgUserRepository::new(pool.clone());
    for index in 0..5 {
        insert_user(&pool, &format!("user{index}@example.com"), None, index).await;
    }
    let grace = insert_user(&pool, "grace@navy.mil", Some("Grace Hopper"), 10).await;

    let by_name = users
        .list(
            &UserFilter::new(Some("HOPPER"), None),
            &PageRequest::default(),
        )
        .await
        .unwrap();
    assert_eq!(by_name.items.len(), 1);

    let wildcard = users
        .list(&UserFilter::new(Some("%"), None), &PageRequest::default())
        .await
        .unwrap();
    assert!(wildcard.items.is_empty(), "% is matched literally");

    let first = users
        .list(&UserFilter::default(), &PageRequest::first(4))
        .await
        .unwrap();
    assert_eq!(first.items.len(), 4);
    let next = PageRequest::from_query(Some(4), first.next_cursor.as_deref()).unwrap();
    let second = users.list(&UserFilter::default(), &next).await.unwrap();
    assert_eq!(second.items.len(), 2);
    assert_eq!(second.next_cursor, None);
    assert_eq!(second.items.last().unwrap().id, grace, "oldest last");

    assert!(
        users
            .set_status(grace, UserStatus::Suspended)
            .await
            .unwrap()
    );
    assert!(
        !users
            .set_status(Uuid::now_v7(), UserStatus::Suspended)
            .await
            .unwrap()
    );
    let suspended = users
        .list(
            &UserFilter::new(None, Some(UserStatus::Suspended)),
            &PageRequest::default(),
        )
        .await
        .unwrap();
    assert_eq!(suspended.items.len(), 1);

    let stats = users.stats().await.unwrap();
    assert_eq!((stats.total, stats.active, stats.suspended), (6, 5, 1));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn audit_log_is_append_only(pool: PgPool) {
    let audit = PgAuditRepository::new(pool.clone());
    let entry = AuditEntry {
        id: Uuid::now_v7(),
        actor_admin_id: Uuid::now_v7(),
        actor_email: "owner@example.com".into(),
        action: AuditAction::UserSuspended,
        target: Some("user:1".into()),
        created_at: now(),
    };
    audit.insert(&entry).await.unwrap();

    let filter = AuditFilter {
        action: Some(AuditAction::UserSuspended),
    };
    let page = audit.list(&filter, &PageRequest::default()).await.unwrap();
    assert_eq!(page.items, vec![entry]);

    let update = sqlx::query("UPDATE audit_logs SET target = NULL")
        .execute(&pool)
        .await;
    let delete = sqlx::query("DELETE FROM audit_logs").execute(&pool).await;
    assert!(
        update.is_err() && delete.is_err(),
        "audit rows cannot change"
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn app_status_upserts_policies_and_maintenance(pool: PgPool) {
    let repository = PgAppStatusRepository::new(pool);
    assert_eq!(
        repository.maintenance().await.unwrap(),
        Maintenance::default()
    );
    assert_eq!(repository.release_policies().await.unwrap(), Vec::new());

    let mut policy = ReleasePolicy {
        platform: Platform::Ios,
        latest_version: "1.2.0".into(),
        latest_build: 15,
        min_supported_build: 10,
        store_url: "https://apps.apple.com/app/id1".into(),
        soft_update_enabled: true,
        remind_after_hours: 24,
        message: None,
        updated_at: now(),
    };
    repository.save_release_policy(&policy).await.unwrap();
    policy.latest_build = 16;
    repository.save_release_policy(&policy).await.unwrap();
    assert_eq!(
        repository.release_policy(Platform::Ios).await.unwrap(),
        Some(policy)
    );
    assert_eq!(
        repository.release_policy(Platform::Android).await.unwrap(),
        None
    );

    let maintenance = Maintenance {
        enabled: true,
        message: Some("Back soon".into()),
        started_at: Some(now()),
    };
    repository.save_maintenance(&maintenance).await.unwrap();
    assert_eq!(repository.maintenance().await.unwrap(), maintenance);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn seeded_roles_match_the_code(pool: PgPool) {
    let roles = PgRoleRepository::new(pool);
    let catalog = permission_catalog();

    for builtin in BuiltinRole::ALL {
        let stored = roles.builtin(builtin).await.unwrap();
        assert_eq!(
            stored.permissions,
            builtin.default_permissions(&catalog),
            "migration and code disagree on the {} role",
            builtin.key()
        );
    }
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn roles_round_trip_and_follow_admins(pool: PgPool) {
    let roles = PgRoleRepository::new(pool.clone());
    let admins = PgAdminRepository::new(pool);
    let mut support = Role {
        id: Uuid::now_v7(),
        builtin: None,
        name: "Support".into(),
        description: "Answers users".into(),
        permissions: PermissionSet::from_keys(["users.view"]),
        created_at: now(),
    };
    roles.insert(&support).await.unwrap();
    let duplicate = Role {
        id: Uuid::now_v7(),
        name: "SUPPORT".into(),
        ..support.clone()
    };
    assert_eq!(
        roles.insert(&duplicate).await.unwrap_err().code(),
        "conflict"
    );

    support.permissions = PermissionSet::from_keys(["users.view", "users.manage"]);
    assert!(roles.update(&support).await.unwrap());
    assert_eq!(roles.find(support.id).await.unwrap(), Some(support.clone()));

    let member = admin("member@example.com");
    admins.insert(&member, "hash").await.unwrap();
    assert!(admins.set_role(member.id, support.id).await.unwrap());
    let loaded = admins.find(member.id).await.unwrap().unwrap();
    assert_eq!(loaded.role, support);
    assert_eq!(roles.admin_count(support.id).await.unwrap(), 1);
    let listed = roles.list().await.unwrap();
    assert_eq!(listed[0].role.builtin, Some(BuiltinRole::Owner));
    assert_eq!(listed.last().unwrap().role.name, "Support");

    admins
        .set_role(member.id, BuiltinRole::Viewer.id())
        .await
        .unwrap();
    assert!(roles.delete(support.id).await.unwrap());
    assert!(!roles.delete(BuiltinRole::Viewer.id()).await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn settings_store_changes_and_bump_the_version(pool: PgPool) {
    let settings = PgSettingsRepository::new(pool.clone());
    let admins = PgAdminRepository::new(pool);
    let owner = admin("owner@example.com");
    admins.insert(&owner, "hash").await.unwrap();

    let empty = settings.load().await.unwrap();
    assert_eq!(empty.version, 0);
    assert_eq!(empty.values, Vec::new());

    let first = settings
        .save(
            &[
                ("settings.company_name".into(), "Acme".into()),
                ("settings.show_disclaimer".into(), "true".into()),
            ],
            owner.id,
            now(),
        )
        .await
        .unwrap();
    let second = settings
        .save(
            &[("settings.company_name".into(), "Acme Ltd".into())],
            owner.id,
            now(),
        )
        .await
        .unwrap();

    let loaded = settings.load().await.unwrap();
    assert_eq!((first, second, loaded.version), (1, 2, 2));
    assert_eq!(
        loaded.values,
        vec![
            ("settings.company_name".to_owned(), "Acme Ltd".to_owned()),
            ("settings.show_disclaimer".to_owned(), "true".to_owned()),
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn feature_switches_store_one_rule_per_key(pool: PgPool) {
    use app_domain::{
        app_status::Platform,
        features::{FeatureRepository, FeatureRule},
    };

    let features = PgFeatureRepository::new(pool.clone());
    let admins = PgAdminRepository::new(pool);
    let owner = admin("owner@example.com");
    admins.insert(&owner, "hash").await.unwrap();
    let targeted = FeatureRule {
        enabled: true,
        platforms: vec![Platform::Android, Platform::Ios],
        min_build: Some(42),
        rollout_percent: 25,
    };
    let off = FeatureRule {
        enabled: false,
        platforms: Vec::new(),
        min_build: None,
        rollout_percent: 100,
    };

    let at = now();

    assert_eq!(features.load().await.unwrap(), Vec::new());
    features
        .save("users.sign_up", &targeted, owner.id, at)
        .await
        .unwrap();
    let first = features.load().await.unwrap();
    features
        .save("users.sign_up", &off, owner.id, now())
        .await
        .unwrap();
    let second = features.load().await.unwrap();

    assert_eq!(first.len(), 1);
    assert_eq!(first[0].rule, targeted);
    assert_eq!(first[0].updated_at, at);
    assert_eq!(second.len(), 1, "saving again replaces the rule");
    assert_eq!(second[0].rule, off);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn translated_text_round_trips_through_jsonb(pool: PgPool) {
    use app_core::locale::Localized;
    use sqlx::types::Json;

    let text = Localized::new().with("en", "Hello").with("bn", "হ্যালো");

    let (back, bangla): (Json<Localized>, Option<String>) =
        sqlx::query_as("SELECT $1::jsonb, $1::jsonb ->> 'bn'")
            .bind(Json(&text))
            .fetch_one(&pool)
            .await
            .unwrap();

    assert_eq!(back.0, text);
    assert_eq!(bangla.as_deref(), Some("হ্যালো"), "SQL can read one language");
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn files_are_recorded_with_their_uploader(pool: PgPool) {
    use app_domain::files::{FileRepository, StoredFile, Uploader, Visibility};

    let files = PgFileRepository::new(pool.clone());
    let admins = PgAdminRepository::new(pool);
    let owner = admin("owner@example.com");
    admins.insert(&owner, "hash").await.unwrap();
    let id = uuid::Uuid::now_v7();
    let file = StoredFile {
        id,
        key: format!("public/2026/12/{id}.png"),
        visibility: Visibility::Public,
        content_type: "image/png".into(),
        original_name: "logo.png".into(),
        size_bytes: 1234,
        width: Some(64),
        height: Some(32),
        sha256: "a".repeat(64),
        uploaded_by: Uploader::Admin(owner.id),
        created_at: now(),
    };

    files.insert(&file).await.unwrap();
    let by_id = files.find(id).await.unwrap();
    let by_key = files.find_by_key(&file.key).await.unwrap();
    files.delete(id).await.unwrap();

    assert_eq!(by_id.as_ref(), Some(&file));
    assert_eq!(by_key, by_id);
    assert_eq!(files.find(id).await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn jobs_are_claimed_once_retried_and_unique(pool: PgPool) {
    use app_domain::jobs::{Job, JobRepository, JobStatus};
    use app_infrastructure::postgres::PgJobRepository;

    let jobs = PgJobRepository::new(pool);
    let at = now();
    let job = |key: Option<&str>| Job {
        id: Uuid::now_v7(),
        kind: "jobs.cleanup".into(),
        payload: serde_json::json!({"n": 1}),
        status: JobStatus::Queued,
        attempts: 0,
        max_attempts: 3,
        run_at: at,
        locked_until: None,
        last_error: None,
        unique_key: key.map(str::to_owned),
        created_at: at,
        finished_at: None,
    };
    let first = job(Some("k"));

    assert!(jobs.insert(&first).await.unwrap());
    assert!(!jobs.insert(&job(Some("k"))).await.unwrap(), "unique key");
    let claimed = jobs
        .claim(at, at + Duration::minutes(10), 10)
        .await
        .unwrap();
    let again = jobs
        .claim(at, at + Duration::minutes(10), 10)
        .await
        .unwrap();
    jobs.fail(first.id, at, "boom", Some(at + Duration::seconds(30)))
        .await
        .unwrap();
    let retried = jobs.find(first.id).await.unwrap().unwrap();
    jobs.fail(first.id, at, "boom", None).await.unwrap();
    let dead = jobs.find(first.id).await.unwrap().unwrap();

    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].attempts, 1);
    assert_eq!(claimed[0].payload, serde_json::json!({"n": 1}));
    assert_eq!(again.len(), 0);
    assert_eq!(retried.status, JobStatus::Queued);
    assert_eq!(dead.status, JobStatus::Dead);
    assert!(jobs.requeue(first.id, at).await.unwrap());
    assert!(jobs.insert(&job(Some("k"))).await.is_ok());

    jobs.ensure_schedule("jobs.cleanup", at).await.unwrap();
    assert!(
        jobs.advance_schedule("jobs.cleanup", at, at + Duration::days(1))
            .await
            .unwrap()
    );
    assert!(
        !jobs
            .advance_schedule("jobs.cleanup", at, at + Duration::days(1))
            .await
            .unwrap()
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn admins_edit_their_profile_and_other_sessions(pool: PgPool) {
    let admins = PgAdminRepository::new(pool.clone());
    let sessions = PgSessionRepository::new(pool);
    let owner = admin("owner@example.com");
    let other = admin("other@example.com");
    admins.insert(&owner, "hash").await.unwrap();
    admins.insert(&other, "hash").await.unwrap();
    let session = |byte: u8, admin_id| AdminSession {
        key: SessionKey([byte; 32]),
        admin_id,
        expires_at: now() + Duration::days(1),
    };
    for value in [
        session(1, owner.id),
        session(2, owner.id),
        session(3, other.id),
    ] {
        sessions.insert(&value).await.unwrap();
    }

    admins.set_name(owner.id, "Ada").await.unwrap();
    let taken = admins
        .set_email(owner.id, &Email::parse("other@example.com").unwrap())
        .await;
    admins
        .set_email(owner.id, &Email::parse("ada@example.com").unwrap())
        .await
        .unwrap();
    let before = sessions.count_active(owner.id, now()).await.unwrap();
    let removed = sessions
        .delete_others(owner.id, &SessionKey([1; 32]))
        .await
        .unwrap();

    let found = admins.find(owner.id).await.unwrap().unwrap();
    assert_eq!(found.name, "Ada");
    assert_eq!(found.email.as_str(), "ada@example.com");
    assert!(taken.is_err(), "emails stay unique");
    assert_eq!((before, removed), (2, 1));
    assert!(sessions.find(&SessionKey([1; 32])).await.unwrap().is_some());
    assert!(sessions.find(&SessionKey([3; 32])).await.unwrap().is_some());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn two_step_sign_in_secrets_codes_and_tokens_are_stored(pool: PgPool) {
    use app_domain::auth::{TwoFactor, TwoFactorRepository};
    use app_infrastructure::postgres::PgTwoFactorRepository;

    let admins = PgAdminRepository::new(pool.clone());
    let tokens = PgOneTimeTokenRepository::new(pool.clone());
    let two_factor = PgTwoFactorRepository::new(pool);
    let owner = admin("owner@example.com");
    admins.insert(&owner, "hash").await.unwrap();
    let pending = TwoFactor {
        admin_id: owner.id,
        secret: vec![7; 20],
        enabled_at: None,
        last_used_step: None,
        created_at: now(),
    };

    assert!(two_factor.save_pending(&pending).await.unwrap());
    assert!(two_factor.enable(owner.id, now(), 100).await.unwrap());
    assert!(
        !two_factor.save_pending(&pending).await.unwrap(),
        "an enabled secret stays"
    );
    assert!(!two_factor.use_step(owner.id, 100).await.unwrap(), "replay");
    assert!(two_factor.use_step(owner.id, 101).await.unwrap());
    two_factor
        .replace_recovery_codes(owner.id, &[[1; 32], [2; 32]])
        .await
        .unwrap();
    assert!(
        two_factor
            .use_recovery_code(owner.id, &[1; 32], now())
            .await
            .unwrap()
    );
    assert!(
        !two_factor
            .use_recovery_code(owner.id, &[1; 32], now())
            .await
            .unwrap()
    );
    assert_eq!(two_factor.recovery_codes_left(owner.id).await.unwrap(), 1);
    let stored = two_factor.find(owner.id).await.unwrap().unwrap();
    assert_eq!(stored.last_used_step, Some(101));
    assert_eq!(stored.secret, vec![7; 20]);

    let step = OneTimeToken {
        id: Uuid::now_v7(),
        admin_id: owner.id,
        purpose: TokenPurpose::SecondStep,
        hash: [9; 32],
        expires_at: now() + Duration::minutes(10),
        failed_attempts: 0,
    };
    tokens.insert(&step).await.unwrap();
    let found = tokens
        .find_active_by_hash(TokenPurpose::SecondStep, &[9; 32], now())
        .await
        .unwrap();
    assert_eq!(
        found.map(|token| token.purpose),
        Some(TokenPurpose::SecondStep)
    );

    two_factor.delete(owner.id).await.unwrap();
    assert_eq!(two_factor.find(owner.id).await.unwrap(), None);
    assert_eq!(two_factor.recovery_codes_left(owner.id).await.unwrap(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn app_accounts_tokens_and_codes_are_stored(pool: PgPool) {
    use app_domain::users::{
        AppUser,
        account::{
            AccountRepository, AppCodeRepository, AppTokenRepository, EmailCode, IdentityProvider,
            TokenPair,
        },
    };
    use app_infrastructure::postgres::{
        PgAccountRepository, PgAppCodeRepository, PgAppTokenRepository,
    };

    let accounts = PgAccountRepository::new(pool.clone());
    let tokens = PgAppTokenRepository::new(pool.clone());
    let codes = PgAppCodeRepository::new(pool.clone());
    let user = AppUser {
        id: Uuid::now_v7(),
        email: "ada@example.com".into(),
        name: Some("Ada".into()),
        status: UserStatus::Active,
        created_at: now(),
        last_sign_in_at: None,
    };

    accounts.create(&user, Some("hash")).await.unwrap();
    let duplicate = accounts
        .create(
            &AppUser {
                id: Uuid::now_v7(),
                ..user.clone()
            },
            None,
        )
        .await;
    let found = accounts
        .find_credentials("ada@example.com")
        .await
        .unwrap()
        .unwrap();
    accounts.record_sign_in(user.id, now()).await.unwrap();

    assert!(matches!(
        duplicate,
        Err(app_core::error::AppError::Conflict(_))
    ));
    assert_eq!(found.user, user);
    assert_eq!(found.password_hash.as_deref(), Some("hash"));

    let family = Uuid::now_v7();
    let pair = TokenPair {
        id: Uuid::now_v7(),
        user_id: user.id,
        family_id: family,
        access_hash: [1; 32],
        refresh_hash: [2; 32],
        access_expires_at: now() + Duration::minutes(15),
        refresh_expires_at: now() + Duration::days(30),
        created_at: now(),
        used_at: None,
        revoked_at: None,
    };
    tokens.insert(&pair).await.unwrap();
    assert_eq!(
        tokens.find_by_access(&[1; 32], now()).await.unwrap(),
        Some(pair.clone())
    );
    assert!(
        tokens
            .find_by_access(&[1; 32], now() + Duration::minutes(16))
            .await
            .unwrap()
            .is_none()
    );
    assert!(tokens.mark_used(pair.id, now()).await.unwrap());
    assert!(
        !tokens.mark_used(pair.id, now()).await.unwrap(),
        "only one refresh wins"
    );
    tokens.revoke_family(family, now()).await.unwrap();
    assert!(
        tokens
            .find_by_access(&[1; 32], now())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        tokens
            .find_by_refresh(&[2; 32])
            .await
            .unwrap()
            .unwrap()
            .revoked_at
            .is_some()
    );

    let code = EmailCode {
        id: Uuid::now_v7(),
        email: "ada@example.com".into(),
        hash: [3; 32],
        expires_at: now() + Duration::minutes(10),
        failed_attempts: 0,
    };
    codes.insert(&code).await.unwrap();
    codes.record_failed_attempt(code.id).await.unwrap();
    let active = codes
        .latest_active("ada@example.com", now())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(active.failed_attempts, 1);
    assert!(codes.consume(code.id, now()).await.unwrap());
    assert!(!codes.consume(code.id, now()).await.unwrap());
    assert!(
        codes
            .latest_active("ada@example.com", now())
            .await
            .unwrap()
            .is_none()
    );

    accounts
        .link_identity(user.id, IdentityProvider::Google, "g-1", now())
        .await
        .unwrap();
    accounts
        .link_identity(user.id, IdentityProvider::Google, "g-1", now())
        .await
        .unwrap();
    let by_identity = accounts
        .find_by_identity(IdentityProvider::Google, "g-1")
        .await
        .unwrap();
    assert_eq!(by_identity.map(|found| found.user.id), Some(user.id));
    assert!(
        accounts
            .find_by_identity(IdentityProvider::Apple, "g-1")
            .await
            .unwrap()
            .is_none()
    );

    assert!(accounts.delete(user.id).await.unwrap());
    assert!(
        tokens.find_by_refresh(&[2; 32]).await.unwrap().is_none(),
        "tokens cascade"
    );
    assert!(
        accounts
            .find_by_identity(IdentityProvider::Google, "g-1")
            .await
            .unwrap()
            .is_none(),
        "identities cascade"
    );
    assert_eq!(
        tokens
            .delete_expired(now() + Duration::days(31))
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        codes
            .delete_expired(now() + Duration::minutes(11))
            .await
            .unwrap(),
        1
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn sign_in_history_identities_and_active_sign_ins_are_read_back(pool: PgPool) {
    use app_domain::users::{
        AppUser,
        account::{
            AccountRepository, AppTokenRepository, IdentityProvider, SignInEvent,
            SignInHistoryRepository, SignInMethod, TokenPair,
        },
    };
    use app_infrastructure::postgres::{
        PgAccountRepository, PgAppTokenRepository, PgSignInHistoryRepository,
    };

    let accounts = PgAccountRepository::new(pool.clone());
    let tokens = PgAppTokenRepository::new(pool.clone());
    let history = PgSignInHistoryRepository::new(pool.clone());
    let users = PgUserRepository::new(pool);
    let at = now();
    let user = AppUser {
        id: Uuid::now_v7(),
        email: "ada@example.com".into(),
        name: None,
        status: UserStatus::Active,
        created_at: at,
        last_sign_in_at: None,
    };
    accounts.create(&user, None).await.unwrap();
    accounts
        .link_identity(user.id, IdentityProvider::Apple, "a-1", at)
        .await
        .unwrap();
    accounts.record_sign_in(user.id, at).await.unwrap();
    for (index, days_ago) in [100_i64, 1, 0].into_iter().enumerate() {
        history
            .record(&SignInEvent {
                id: Uuid::now_v7(),
                user_id: user.id,
                method: if index == 0 {
                    SignInMethod::Register
                } else {
                    SignInMethod::Apple
                },
                ip: Some("203.0.113.9".into()),
                user_agent: Some("KMP/1.0".into()),
                at: at - Duration::days(days_ago),
            })
            .await
            .unwrap();
    }
    for (family, revoked) in [(Uuid::now_v7(), false), (Uuid::now_v7(), true)] {
        let id = Uuid::now_v7();
        let byte = u8::from(revoked);
        tokens
            .insert(&TokenPair {
                id,
                user_id: user.id,
                family_id: family,
                access_hash: [10 + byte; 32],
                refresh_hash: [20 + byte; 32],
                access_expires_at: at + Duration::minutes(15),
                refresh_expires_at: at + Duration::days(30),
                created_at: at,
                used_at: None,
                revoked_at: None,
            })
            .await
            .unwrap();
        if revoked {
            tokens.revoke_family(family, at).await.unwrap();
        }
    }

    let latest = history.for_user(user.id, 2).await.unwrap();
    let deleted = history
        .delete_before(at - Duration::days(90))
        .await
        .unwrap();

    assert_eq!(latest.len(), 2);
    assert_eq!(latest[0].at, at, "newest first");
    assert_eq!(latest[0].method, SignInMethod::Apple);
    assert_eq!(latest[0].ip.as_deref(), Some("203.0.113.9"));
    assert_eq!(deleted, 1);
    assert_eq!(history.for_user(user.id, 20).await.unwrap().len(), 2);
    assert_eq!(
        accounts.identities(user.id).await.unwrap(),
        [IdentityProvider::Apple]
    );
    assert_eq!(tokens.count_active_families(user.id, at).await.unwrap(), 1);
    assert_eq!(
        users.find(user.id).await.unwrap().unwrap().last_sign_in_at,
        Some(at)
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn devices_check_in_move_push_tokens_and_lose_deleted_users(pool: PgPool) {
    use app_domain::{
        devices::{DeviceCheckIn, DeviceFilter, DeviceRepository},
        users::{AppUser, account::AccountRepository},
    };
    use app_infrastructure::postgres::{PgAccountRepository, PgDeviceRepository};

    let devices = PgDeviceRepository::new(pool.clone());
    let accounts = PgAccountRepository::new(pool);
    let user = AppUser {
        id: Uuid::now_v7(),
        email: "ada@example.com".into(),
        name: None,
        status: UserStatus::Active,
        created_at: now(),
        last_sign_in_at: None,
    };
    accounts.create(&user, None).await.unwrap();
    let check_in = |installation_id, token: Option<&str>| DeviceCheckIn {
        installation_id,
        platform: Platform::Android,
        app_version: "1.2.0".into(),
        build: 12,
        os_version: Some("15".into()),
        model: Some("Pixel 9".into()),
        locale: Some("bn-BD".into()),
        push_token: token.map(str::to_owned),
        test_build: false,
    };
    let phone = Uuid::now_v7();
    let tablet = Uuid::now_v7();

    let first = devices
        .check_in(&check_in(phone, Some("fcm-1")), Some(user.id), now())
        .await
        .unwrap();
    let again = devices
        .check_in(
            &check_in(phone, Some("fcm-1")),
            Some(user.id),
            now() + Duration::hours(1),
        )
        .await
        .unwrap();
    devices
        .check_in(&check_in(tablet, Some("fcm-1")), None, now())
        .await
        .unwrap();
    let by_user = devices
        .list(
            &DeviceFilter {
                user_id: Some(user.id),
                ..DeviceFilter::default()
            },
            &PageRequest::first(10),
        )
        .await
        .unwrap();
    let stats = devices.stats(now() - Duration::days(30)).await.unwrap();

    assert_eq!(first.id, again.id);
    assert_eq!(again.created_at, first.created_at);
    assert_eq!(again.user_email.as_deref(), Some("ada@example.com"));
    assert_eq!(by_user.items.len(), 1);
    assert_eq!(
        by_user.items[0].push_token, None,
        "the token moved to the tablet"
    );
    assert_eq!(stats.total, 2);
    assert_eq!(stats.with_push, 1);
    assert_eq!(stats.by_platform, vec![(Platform::Android, 2)]);

    accounts.delete(user.id).await.unwrap();
    let search = devices
        .list(
            &DeviceFilter::new(Some("pixel"), None),
            &PageRequest::first(10),
        )
        .await
        .unwrap();
    assert_eq!(search.items.len(), 2);
    assert!(search.items.iter().all(|device| device.user_id.is_none()));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn pages_round_trip_with_a_revision_check(pool: PgPool) {
    use app_core::locale::Localized;
    use app_domain::{
        pages::{Page, PageRepository},
        shared::check_markdown,
    };
    use app_infrastructure::postgres::PgPageRepository;

    let pages = PgPageRepository::new(pool);
    // The migration seeds a published About page in valid Markdown.
    let about = pages.by_slug("about").await.unwrap().unwrap();
    assert!(about.published);
    for (_, body) in about.body.iter() {
        assert_eq!(check_markdown(body), Ok(()));
    }
    let page = Page {
        id: Uuid::now_v7(),
        slug: "help".into(),
        title: Localized::new().with("en", "Help").with("bn", "সাহায্য"),
        description: Localized::new(),
        body: Localized::new().with("en", "## Start\n\nOpen the app."),
        published: false,
        revision: 1,
        created_at: now(),
        updated_at: now(),
        updated_by: None,
    };

    pages.insert(&page).await.unwrap();
    let duplicate = pages
        .insert(&Page {
            id: Uuid::now_v7(),
            ..page.clone()
        })
        .await;
    let saved = Page {
        published: true,
        revision: 2,
        ..page.clone()
    };
    let first_save = pages.update(&saved).await.unwrap();
    let stale_save = pages.update(&saved).await.unwrap();

    assert_eq!(duplicate.unwrap_err().code(), "conflict");
    assert!(first_save);
    assert!(!stale_save, "revision 1 → 2 only once");
    assert_eq!(pages.get(page.id).await.unwrap(), Some(saved));
    assert_eq!(pages.count().await.unwrap(), 2);
    assert_eq!(
        pages
            .list()
            .await
            .unwrap()
            .iter()
            .map(|row| row.slug.as_str())
            .collect::<Vec<_>>(),
        ["about", "help"]
    );
    assert_eq!(pages.list().await.unwrap()[0].languages, ["bn", "en"]);
    assert!(pages.delete(page.id).await.unwrap());
    assert_eq!(pages.get(page.id).await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn legal_versions_are_final_once_published_and_acceptances_unique(pool: PgPool) {
    use app_core::locale::Localized;
    use app_domain::{
        app_status::Platform,
        legal::{AcceptanceSource, LegalAcceptance, LegalDocType, LegalRepository, LegalVersion},
    };
    use app_infrastructure::postgres::PgLegalRepository;

    let legal = PgLegalRepository::new(pool.clone());
    let user = insert_user(&pool, "ada@example.com", None, 0).await;
    let draft = LegalVersion {
        id: Uuid::now_v7(),
        doc_type: LegalDocType::Terms,
        version: 1,
        title: Localized::new().with("en", "Terms"),
        body: Localized::new().with("en", "## Rules\n\nBe kind."),
        change_summary: Localized::new(),
        requires_acceptance: true,
        effective_at: None,
        published_at: None,
        published_by: None,
        revision: 1,
        created_at: now(),
        updated_at: now(),
    };

    legal.insert(&draft).await.unwrap();
    let second_draft = legal
        .insert(&LegalVersion {
            id: Uuid::now_v7(),
            version: 2,
            ..draft.clone()
        })
        .await;
    let published = LegalVersion {
        effective_at: Some(now()),
        published_at: Some(now()),
        revision: 2,
        ..draft.clone()
    };
    assert!(legal.save_draft(&published).await.unwrap());
    let edit_after = legal
        .save_draft(&LegalVersion {
            revision: 3,
            ..published.clone()
        })
        .await
        .unwrap();
    let raw_update = sqlx::query("UPDATE legal_versions SET body = '{}' WHERE id = $1")
        .bind(draft.id)
        .execute(&pool)
        .await;
    let raw_delete = sqlx::query("DELETE FROM legal_versions WHERE id = $1")
        .bind(draft.id)
        .execute(&pool)
        .await;
    let acceptance = LegalAcceptance {
        id: Uuid::now_v7(),
        user_id: user,
        version_id: draft.id,
        doc_type: LegalDocType::Terms,
        version: 1,
        locale: "en".into(),
        body_sha256: "a".repeat(64),
        source: AcceptanceSource::Signup,
        platform: Platform::Ios,
        app_build: Some(42),
        accepted_at: now(),
    };
    let first = legal.record_acceptance(&acceptance).await.unwrap();
    let again = legal
        .record_acceptance(&LegalAcceptance {
            id: Uuid::now_v7(),
            ..acceptance.clone()
        })
        .await
        .unwrap();

    assert_eq!(
        second_draft.unwrap_err().code(),
        "conflict",
        "one draft per document"
    );
    assert!(!edit_after, "a published version is not a draft any more");
    assert!(
        raw_update
            .unwrap_err()
            .to_string()
            .contains("cannot change")
    );
    assert!(raw_delete.is_err());
    assert_eq!(legal.get(draft.id).await.unwrap(), Some(published));
    assert!(first);
    assert!(!again);
    assert_eq!(
        legal.accepted_versions(user).await.unwrap(),
        [(LegalDocType::Terms, 1)]
    );
    let counts = legal.acceptance_counts(LegalDocType::Terms).await.unwrap();
    assert_eq!(counts.len(), 1);
    assert_eq!(
        (counts[0].source, counts[0].count),
        (AcceptanceSource::Signup, 1)
    );
    assert_eq!(
        legal.versions(LegalDocType::Privacy).await.unwrap(),
        Vec::new()
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn the_landing_page_is_one_row_saved_by_revision(pool: PgPool) {
    use app_core::locale::Localized;
    use app_domain::landing::{Landing, LandingContent, LandingRepository};
    use app_infrastructure::postgres::PgLandingRepository;

    let landing = PgLandingRepository::new(pool.clone());
    let version = |title: &str, revision: u32| Landing {
        content: LandingContent {
            hero_title: Localized::new().with("en", title).with("bn", "শিরোনাম"),
            button_link: "/contact".into(),
            ..LandingContent::default()
        },
        revision,
        updated_at: chrono::DateTime::from_timestamp(1_767_225_600, 0),
    };
    let owner = admin("owner@example.com");
    let by = owner.id;

    let before = landing.get().await.unwrap();
    let unknown_admin = landing.save(&version("No", 1), by).await;
    PgAdminRepository::new(pool.clone())
        .insert(&owner, "hash")
        .await
        .unwrap();
    let first = landing.save(&version("First", 1), by).await.unwrap();
    let also_first = landing.save(&version("Lost", 1), by).await.unwrap();
    let second = landing.save(&version("Second", 2), by).await.unwrap();
    let stale = landing.save(&version("Lost", 2), by).await.unwrap();
    let second_row = sqlx::query(
        "INSERT INTO landing_page (only_row, content, revision, updated_at)
         VALUES (FALSE, '{}', 1, now())",
    )
    .execute(&pool)
    .await;

    assert_eq!(before, None);
    assert!(unknown_admin.is_err());
    assert!(first && second);
    assert!(!also_first && !stale);
    assert_eq!(landing.get().await.unwrap(), Some(version("Second", 2)));
    assert!(second_row.is_err());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn faqs_keep_order_check_revisions_and_import_all_or_nothing(pool: PgPool) {
    use app_core::locale::{Locales, Localized};
    use app_domain::{
        faqs::{Faq, FaqInput, FaqRepository},
        shared::check_markdown,
    };
    use app_infrastructure::postgres::PgFaqRepository;

    let faqs = PgFaqRepository::new(pool.clone());
    let seeded = faqs.list().await.unwrap();
    let faq = |question: &str, position: u32| Faq {
        id: Uuid::now_v7(),
        question: Localized::new().with("en", question),
        answer: Localized::new().with("en", "Yes."),
        active: true,
        position,
        revision: 1,
        created_at: now(),
        updated_at: now(),
        updated_by: None,
    };

    let first = seeded[0].clone();
    let saved = faqs
        .update(&Faq {
            active: false,
            revision: 2,
            ..first.clone()
        })
        .await
        .unwrap();
    let stale = faqs
        .update(&Faq {
            revision: 2,
            ..first.clone()
        })
        .await
        .unwrap();
    faqs.set_positions(&[(seeded[0].id, 2), (seeded[1].id, 1)])
        .await
        .unwrap();
    let reordered = faqs.list().await.unwrap();
    let mut broken = faq("Duplicate id?", 9);
    broken.id = seeded[3].id;
    let failed = faqs.import(&[faq("Kept out?", 8), broken], false).await;
    let after_failure = faqs.list().await.unwrap().len();
    faqs.import(&[faq("Only?", 1)], true).await.unwrap();
    let replaced = faqs.list().await.unwrap();

    assert_eq!(seeded.len(), 4, "the starting FAQs");
    for faq in &seeded {
        let input = FaqInput {
            question: faq.question.clone(),
            answer: faq.answer.clone(),
            active: faq.active,
        };
        input.validate(&Locales::parse("en,bn").unwrap()).unwrap();
        check_markdown(faq.answer.exact("bn").unwrap()).unwrap();
    }
    assert!(saved);
    assert!(!stale);
    assert_eq!(reordered[0].id, seeded[1].id);
    assert!(!reordered[1].active);
    assert!(failed.is_err());
    assert_eq!(after_failure, 4, "nothing imported when one row fails");
    assert_eq!(replaced.len(), 1);
    assert_eq!(
        faqs.get(replaced[0].id).await.unwrap(),
        Some(replaced[0].clone())
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn notices_filter_by_status_page_and_check_revisions(pool: PgPool) {
    use app_core::{locale::Localized, pagination::PageRequest};
    use app_domain::{
        app_status::Platform,
        notices::{Notice, NoticeFilter, NoticeRepository, NoticeStatus, Severity},
    };
    use app_infrastructure::postgres::PgNoticeRepository;
    use chrono::Duration;

    let notices = PgNoticeRepository::new(pool.clone());
    let at = now();
    let notice = |title: &str, starts: i64, ends: Option<i64>, active: bool, created: i64| Notice {
        id: Uuid::now_v7(),
        title: Localized::new().with("en", title),
        body: Localized::new().with("en", "Details."),
        image_url: Some("https://cdn.example.com/a.png".into()),
        severity: Severity::Warning,
        platforms: vec![Platform::Android, Platform::Web],
        starts_at: at + Duration::hours(starts),
        ends_at: ends.map(|hours| at + Duration::hours(hours)),
        active,
        revision: 1,
        created_at: at + Duration::seconds(created),
        updated_at: at,
        updated_by: None,
    };
    let live = notice("Live", -1, Some(1), true, 4);
    for row in [
        live.clone(),
        notice("Scheduled", 1, None, true, 3),
        notice("Ended", -2, Some(-1), true, 2),
        notice("Hidden", -1, None, false, 1),
    ] {
        notices.insert(&row).await.unwrap();
    }
    let status = |status| NoticeFilter {
        status: Some(status),
    };
    let titles = |page: &app_core::pagination::Page<Notice>| -> Vec<String> {
        page.items
            .iter()
            .map(|n| n.title.exact("en").unwrap().to_owned())
            .collect()
    };

    let first = notices
        .list(&NoticeFilter::default(), at, &PageRequest::first(3))
        .await
        .unwrap();
    let rest = notices
        .list(
            &NoticeFilter::default(),
            at,
            &PageRequest::from_query(Some(3), first.next_cursor.as_deref()).unwrap(),
        )
        .await
        .unwrap();
    let mut results = Vec::new();
    for wanted in NoticeStatus::ALL {
        results.push(titles(
            &notices
                .list(&status(wanted), at, &PageRequest::default())
                .await
                .unwrap(),
        ));
    }
    let shown = notices.live(at).await.unwrap();
    let saved = notices
        .update(&Notice {
            severity: Severity::Critical,
            revision: 2,
            ..live.clone()
        })
        .await
        .unwrap();
    let stale = notices
        .update(&Notice {
            revision: 2,
            ..live.clone()
        })
        .await
        .unwrap();
    let bad_end = notices
        .insert(&Notice {
            ends_at: Some(at - Duration::hours(5)),
            ..notice("Bad", -1, None, true, 9)
        })
        .await;

    assert_eq!(titles(&first), ["Live", "Scheduled", "Ended"]);
    assert_eq!(titles(&rest), ["Hidden"]);
    assert_eq!(
        results,
        [
            vec!["Live"],
            vec!["Scheduled"],
            vec!["Ended"],
            vec!["Hidden"]
        ]
    );
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0], live, "platforms, image and dates round-trip");
    assert!(saved);
    assert!(!stale);
    assert!(
        bad_end.is_err(),
        "the table refuses an end before the start"
    );
    assert!(notices.delete(live.id).await.unwrap());
    assert_eq!(notices.get(live.id).await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn banners_filter_count_clicks_and_check_revisions(pool: PgPool) {
    use app_core::{locale::Localized, pagination::PageRequest};
    use app_domain::{
        app_status::Platform,
        banners::{Banner, BannerFilter, BannerLink, BannerRepository, BannerStatus, Placement},
    };
    use app_infrastructure::postgres::PgBannerRepository;
    use chrono::Duration;

    let banners = PgBannerRepository::new(pool.clone());
    let at = now();
    let banner =
        |title: &str, placement, starts: i64, ends: Option<i64>, active: bool, created: i64| {
            Banner {
                id: Uuid::now_v7(),
                title: Localized::new().with("en", title).with("bn", "অফার"),
                image_url: Localized::new().with("en", "https://cdn.example.com/en.png"),
                link: Some(BannerLink::Screen("plans/pro".into())),
                placement,
                priority: 70,
                platforms: vec![Platform::Ios],
                starts_at: at + Duration::hours(starts),
                ends_at: ends.map(|hours| at + Duration::hours(hours)),
                active,
                clicks: 0,
                revision: 1,
                created_at: at + Duration::seconds(created),
                updated_at: at,
                updated_by: None,
            }
        };
    let live = banner("Live top", Placement::HomeTop, -1, Some(1), true, 4);
    for row in [
        live.clone(),
        banner("Live more", Placement::More, -1, None, true, 3),
        banner("Ended top", Placement::HomeTop, -2, Some(-1), true, 2),
        banner("Hidden", Placement::HomeFeed, -1, None, false, 1),
    ] {
        banners.insert(&row).await.unwrap();
    }
    let titles = |rows: &[Banner]| -> Vec<String> {
        rows.iter()
            .map(|b| b.title.exact("en").unwrap().to_owned())
            .collect()
    };
    let list = |status, placement| {
        let banners = &banners;
        async move {
            banners
                .list(
                    &BannerFilter { status, placement },
                    at,
                    &PageRequest::default(),
                )
                .await
                .unwrap()
                .items
        }
    };

    let top = list(None, Some(Placement::HomeTop)).await;
    let live_rows = list(Some(BannerStatus::Live), None).await;
    let shown = banners.live(at).await.unwrap();
    assert!(banners.add_click(live.id, at).await.unwrap());
    assert!(banners.add_click(live.id, at).await.unwrap());
    let ended_id = top[1].id;
    let ended_click = banners.add_click(ended_id, at).await.unwrap();
    let saved = banners
        .update(&Banner {
            priority: 5,
            clicks: 0,
            revision: 2,
            ..live.clone()
        })
        .await
        .unwrap();
    let stale = banners
        .update(&Banner {
            revision: 2,
            ..live.clone()
        })
        .await
        .unwrap();
    let after = banners.get(live.id).await.unwrap().unwrap();
    let bad_link = banners
        .insert(&Banner {
            link: None,
            ..banner("x", Placement::More, 0, None, true, 9)
        })
        .await;
    let raw_bad_link = sqlx::query("UPDATE banners SET link = 'javascript:x' WHERE id = $1")
        .bind(live.id)
        .execute(&pool)
        .await;

    assert_eq!(titles(&top), ["Live top", "Ended top"]);
    assert_eq!(titles(&live_rows), ["Live top", "Live more"]);
    assert_eq!(shown.len(), 2);
    assert_eq!(
        shown[0], live,
        "languages, link, platforms and dates round-trip"
    );
    assert!(!ended_click, "an ended banner counts no clicks");
    assert!(saved);
    assert!(!stale);
    assert_eq!(
        (after.priority, after.clicks),
        (5, 2),
        "a save never resets clicks"
    );
    assert!(bad_link.is_ok(), "no link is fine");
    assert!(
        raw_bad_link.is_err(),
        "the table refuses other link schemes"
    );
    assert!(banners.delete(live.id).await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn media_joins_files_finds_copies_and_uses(pool: PgPool) {
    use app_core::pagination::PageRequest;
    use app_domain::{
        files::{FileRepository, StoredFile, Uploader, Visibility},
        media::{MediaFilter, MediaItem, MediaRepository, MediaUsage, UsedIn},
    };
    use app_infrastructure::postgres::{PgMediaRepository, PgMediaUsage};

    let files = PgFileRepository::new(pool.clone());
    let media = PgMediaRepository::new(pool.clone());
    let usage = PgMediaUsage::new(pool.clone(), "en");
    let at = now();
    let item = |name: &str, title: &str, hash: char, seconds: i64| {
        let id = Uuid::now_v7();
        MediaItem {
            file: StoredFile {
                id,
                key: format!("public/2026/12/{id}.png"),
                visibility: Visibility::Public,
                content_type: "image/png".into(),
                original_name: name.into(),
                size_bytes: 1234,
                width: Some(1200),
                height: Some(500),
                sha256: hash.to_string().repeat(64),
                uploaded_by: Uploader::System,
                created_at: at + Duration::seconds(seconds),
            },
            title: title.into(),
            alt_text: String::new(),
            revision: 1,
            updated_at: at,
            updated_by: None,
        }
    };
    let sale = item("summer-sale.png", "Summer sale", 'a', 2);
    let logo = item("logo_100%.png", "Logo", 'b', 1);
    for row in [&sale, &logo] {
        files.insert(&row.file).await.unwrap();
        media.insert(row).await.unwrap();
    }
    let search = |text: &str| MediaFilter {
        search: Some(text.into()),
    };

    let all = media
        .list(&MediaFilter::default(), &PageRequest::default())
        .await
        .unwrap();
    let by_name = media
        .list(&search("100%"), &PageRequest::default())
        .await
        .unwrap();
    let by_title = media
        .list(&search("SUMMER"), &PageRequest::default())
        .await
        .unwrap();
    let wildcard = media
        .list(&search("_"), &PageRequest::default())
        .await
        .unwrap();
    let copy = media.find_by_hash(&"a".repeat(64)).await.unwrap();
    let saved = media
        .update(&MediaItem {
            title: "Sale".into(),
            alt_text: "A sale".into(),
            revision: 2,
            ..sale.clone()
        })
        .await
        .unwrap();
    let stale = media
        .update(&MediaItem {
            revision: 2,
            ..sale.clone()
        })
        .await
        .unwrap();

    sqlx::query("UPDATE pages SET body = jsonb_build_object('en', $1::text) WHERE slug = 'about'")
        .bind(format!("Hello\n\n![Sale]({})", sale.path()))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO notices (id, title, body, image_url, severity, starts_at, created_at, updated_at)
         VALUES ($1, '{\"en\": \"Sale notice\"}', '{\"en\": \"x\"}', $2, 'info', now(), now(), now())",
    )
    .bind(Uuid::now_v7())
    .bind(sale.path())
    .execute(&pool)
    .await
    .expect("the notices check accepts library paths");
    sqlx::query(
        "INSERT INTO landing_page (content, revision, updated_at)
         VALUES (jsonb_build_object(
                     'hero_image_url', 'https://cdn.example.com/hero.png',
                     'screenshots', jsonb_build_array(jsonb_build_object('image_url', $1::text))
                 ), 1, now())",
    )
    .bind(sale.path())
    .execute(&pool)
    .await
    .unwrap();
    let uses = usage.uses_of(&sale.path()).await.unwrap();
    let unused = usage.uses_of(&logo.path()).await.unwrap();
    let bad_notice = sqlx::query(
        "INSERT INTO notices (id, title, body, image_url, severity, starts_at, created_at, updated_at)
         VALUES ($1, '{}', '{}', '/files/private/x.png', 'info', now(), now(), now())",
    )
    .bind(Uuid::now_v7())
    .execute(&pool)
    .await;
    files.delete(logo.id()).await.unwrap();

    let titles = |page: &app_core::pagination::Page<MediaItem>| -> Vec<String> {
        page.items.iter().map(|item| item.title.clone()).collect()
    };
    assert_eq!(titles(&all), ["Summer sale", "Logo"]);
    assert_eq!(all.items[0], sale, "the file round-trips through the join");
    assert_eq!(titles(&by_name), ["Logo"], "% is literal");
    assert_eq!(titles(&by_title), ["Summer sale"]);
    assert_eq!(
        titles(&wildcard),
        ["Logo"],
        "_ is literal: only logo_100%.png has one"
    );
    assert_eq!(copy.map(|item| item.id()), Some(sale.id()));
    assert!(saved);
    assert!(!stale);
    let mut kinds: Vec<(UsedIn, String)> = uses.into_iter().map(|u| (u.used_in, u.label)).collect();
    kinds.sort();
    assert_eq!(
        kinds,
        [
            (UsedIn::Page, "About us".to_owned()),
            (UsedIn::Notice, "Sale notice".to_owned()),
            (UsedIn::Landing, "Landing page".to_owned())
        ]
    );
    assert_eq!(unused, []);
    assert!(bad_notice.is_err(), "private files can't be notice images");
    assert_eq!(
        media.get(logo.id()).await.unwrap(),
        None,
        "deleting the file removes the row"
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn pushes_choose_recipients_once_record_results_and_count_events(pool: PgPool) {
    use app_core::locale::Localized;
    use app_domain::{
        devices::{DeviceCheckIn, DeviceRepository},
        push::{
            Audience, PushAction, PushEvent, PushEventKind, PushFilter, PushRepository, PushStats,
            PushStatus, SendResult,
        },
        users::{AppUser, account::AccountRepository},
    };
    use app_infrastructure::postgres::{PgAccountRepository, PgDeviceRepository, PgPushRepository};

    let pushes = PgPushRepository::new(pool.clone());
    let devices = PgDeviceRepository::new(pool.clone());
    let user = AppUser {
        id: Uuid::now_v7(),
        email: "ada@example.com".into(),
        name: None,
        status: UserStatus::Active,
        created_at: now(),
        last_sign_in_at: None,
    };
    PgAccountRepository::new(pool.clone())
        .create(&user, None)
        .await
        .unwrap();
    let check_in = |platform, locale: &str, token: &str| DeviceCheckIn {
        installation_id: Uuid::now_v7(),
        platform,
        app_version: "1.0.0".into(),
        build: 1,
        os_version: None,
        model: None,
        locale: Some(locale.into()),
        push_token: Some(token.into()),
        test_build: false,
    };
    let bangla = check_in(Platform::Android, "bn-BD", "t-bn");
    devices
        .check_in(&bangla, Some(user.id), now())
        .await
        .unwrap();
    devices
        .check_in(&check_in(Platform::Ios, "en_US", "t-en"), None, now())
        .await
        .unwrap();
    devices
        .check_in(&check_in(Platform::Web, "bn", "t-web"), None, now())
        .await
        .unwrap();
    let push = app_domain::push::Push {
        id: Uuid::now_v7(),
        title: Localized::new().with("en", "Offer"),
        body: Localized::new().with("en", "Half price"),
        image_url: Some("/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.png".into()),
        action: PushAction::Screen {
            screen: app_domain::push::DeepLinkScreen::NoticeDetails,
            param: Some("42".into()),
        },
        audience: Audience::default(),
        status: PushStatus::Draft,
        scheduled_at: None,
        sent_at: None,
        finished_at: None,
        last_error: None,
        stats: PushStats::default(),
        revision: 1,
        created_at: now(),
        created_by: None,
        updated_at: now(),
        updated_by: None,
    };
    pushes.insert(&push).await.unwrap();
    let bangla_only = Audience {
        locales: vec!["bn".into()],
        ..Audience::default()
    };
    let user_only = Audience {
        user: pushes.find_user("ada@EXAMPLE.com").await.unwrap(),
        ..Audience::default()
    };

    let everyone = pushes.count_audience(&Audience::default()).await.unwrap();
    let in_bangla = pushes.count_audience(&bangla_only).await.unwrap();
    let for_user = pushes.count_audience(&user_only).await.unwrap();
    assert_eq!(
        (everyone, in_bangla, for_user),
        (2, 1, 1),
        "web devices get no push"
    );
    assert_eq!(
        pushes.get(push.id).await.unwrap().as_ref(),
        Some(&push),
        "round trip"
    );

    assert!(
        pushes
            .set_status(push.id, &[PushStatus::Draft], PushStatus::Sending, now())
            .await
            .unwrap()
    );
    assert!(
        !pushes
            .set_status(push.id, &[PushStatus::Draft], PushStatus::Sending, now())
            .await
            .unwrap()
    );
    assert_eq!(pushes.choose_recipients(&push, now()).await.unwrap(), 2);
    assert_eq!(
        pushes.choose_recipients(&push, now()).await.unwrap(),
        0,
        "chosen once"
    );
    let pending = pushes.pending_recipients(push.id, 10).await.unwrap();
    let results: Vec<_> = pending
        .into_iter()
        .map(|recipient| {
            let result = if recipient.token == "t-en" {
                SendResult::InvalidToken
            } else {
                SendResult::Sent
            };
            (recipient, result)
        })
        .collect();
    pushes.record_results(&results, now()).await.unwrap();
    let opened = pushes
        .record_event(
            bangla.installation_id,
            &PushEvent {
                push_id: push.id,
                kind: PushEventKind::Opened,
                at: now(),
            },
        )
        .await
        .unwrap();
    let again = pushes
        .record_event(
            bangla.installation_id,
            &PushEvent {
                push_id: push.id,
                kind: PushEventKind::ListOpened,
                at: now(),
            },
        )
        .await
        .unwrap();
    let stranger = pushes
        .record_event(
            Uuid::now_v7(),
            &PushEvent {
                push_id: push.id,
                kind: PushEventKind::Opened,
                at: now(),
            },
        )
        .await
        .unwrap();

    let stats = pushes.get(push.id).await.unwrap().unwrap().stats;
    assert_eq!(pushes.pending_recipients(push.id, 10).await.unwrap(), []);
    assert_eq!(
        (
            stats.total.targeted,
            stats.total.sent,
            stats.total.failed,
            stats.total.opened
        ),
        (2, 1, 1, 1)
    );
    assert_eq!(stats.by_platform.len(), 2);
    assert!(opened && again && !stranger);
    assert_eq!(
        pushes.count_audience(&Audience::default()).await.unwrap(),
        1,
        "the dead token is gone"
    );
    let tokens: Vec<Option<String>> = sqlx::query_scalar("SELECT token FROM push_recipients")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(tokens, [None, None], "tokens are dropped once tried");
    assert!(
        !pushes.delete_draft(push.id).await.unwrap(),
        "sent pushes stay"
    );
    let listed = pushes
        .list(
            &PushFilter {
                status: Some(PushStatus::Sending),
            },
            &app_core::pagination::PageRequest::default(),
        )
        .await
        .unwrap();
    assert_eq!(listed.items.len(), 1);
    assert_eq!(listed.items[0].stats.total.sent, 1);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn test_devices_are_test_builds_or_marked_and_keep_their_mark(pool: PgPool) {
    use app_domain::{
        app_status::Platform,
        devices::{DeviceCheckIn, DeviceFilter, DeviceRepository},
        push::PushRepository,
    };
    use app_infrastructure::postgres::{PgDeviceRepository, PgPushRepository};

    let devices = PgDeviceRepository::new(pool.clone());
    let pushes = PgPushRepository::new(pool);
    let check_in = |platform, token: &str, test_build| DeviceCheckIn {
        installation_id: Uuid::now_v7(),
        platform,
        app_version: "1.0.0".into(),
        build: 1,
        os_version: None,
        model: None,
        locale: None,
        push_token: Some(token.into()),
        test_build,
    };
    let uat = devices
        .check_in(&check_in(Platform::Android, "uat", true), None, now())
        .await
        .unwrap();
    let qa = check_in(Platform::Ios, "qa", false);
    let qa_phone = devices.check_in(&qa, None, now()).await.unwrap();
    devices
        .check_in(&check_in(Platform::Android, "customer", false), None, now())
        .await
        .unwrap();

    let marked = devices
        .set_test_marked(qa_phone.id, true)
        .await
        .unwrap()
        .unwrap();
    let again = devices
        .check_in(&qa, None, now() + Duration::hours(1))
        .await
        .unwrap();
    let missing = devices.set_test_marked(Uuid::now_v7(), true).await.unwrap();
    let listed = devices
        .list(
            &DeviceFilter {
                test_only: true,
                ..DeviceFilter::default()
            },
            &PageRequest::first(10),
        )
        .await
        .unwrap();
    let stats = devices.stats(now() - Duration::days(30)).await.unwrap();
    let counts = pushes.test_device_counts().await.unwrap();
    let ios = pushes.test_devices(Some(Platform::Ios), 50).await.unwrap();
    let all = pushes.test_devices(None, 50).await.unwrap();

    assert!(uat.test_build && uat.is_test());
    assert!(marked.test_marked && !marked.test_build);
    assert!(again.test_marked, "a check-in keeps the admin's mark");
    assert!(missing.is_none());
    assert_eq!(listed.items.len(), 2);
    assert_eq!(stats.test, 2);
    assert_eq!((counts.android, counts.ios), (1, 1));
    assert_eq!(ios.len(), 1);
    assert_eq!(ios[0].token, "qa");
    assert_eq!(all[0].token, "qa", "most recently seen first");
    assert_eq!(all.len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn push_templates_keep_unique_names_revisions_and_use_counts(pool: PgPool) {
    use app_core::{error::AppError, locale::Localized};
    use app_domain::push::{DeepLinkScreen, PushAction, PushTemplate, PushTemplateRepository};
    use app_infrastructure::postgres::PgPushTemplateRepository;

    let templates = PgPushTemplateRepository::new(pool);
    let template = |name: &str, action| PushTemplate {
        id: Uuid::now_v7(),
        name: name.into(),
        title: Localized::new()
            .with("en", "Eid offer")
            .with("bn", "ঈদ অফার"),
        body: Localized::new().with("en", "Half price today."),
        image_url: Some("/files/public/eid.png".into()),
        action,
        use_count: 0,
        last_used_at: None,
        revision: 1,
        created_at: now(),
        created_by: None,
        updated_at: now(),
        updated_by: None,
    };
    let eid = template(
        "Eid offer",
        PushAction::Screen {
            screen: DeepLinkScreen::NoticeDetails,
            param: Some("42".into()),
        },
    );
    let update = template("App update", PushAction::AppUpdate);
    templates.insert(&eid).await.unwrap();
    templates.insert(&update).await.unwrap();

    let taken = templates
        .insert(&template("EID OFFER", PushAction::Inbox))
        .await;
    templates.mark_used(eid.id, now()).await.unwrap();
    let saved = templates
        .update(&PushTemplate {
            name: "Eid sale".into(),
            action: PushAction::WebUrl("https://example.com/eid".into()),
            revision: 2,
            ..eid.clone()
        })
        .await
        .unwrap();
    let stale = templates
        .update(&PushTemplate {
            revision: 2,
            ..eid.clone()
        })
        .await
        .unwrap();
    let all = templates.list(None, 10).await.unwrap();
    let by_title = templates.list(Some("ঈদ"), 10).await.unwrap();
    let got = templates.get(eid.id).await.unwrap().unwrap();
    let deleted = templates.delete(update.id).await.unwrap();

    assert!(matches!(taken, Err(AppError::Conflict(_))));
    assert!(saved);
    assert!(!stale, "an old revision is refused");
    assert_eq!(
        all.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["App update", "Eid sale"],
        "by name"
    );
    assert_eq!(by_title.len(), 2, "both share the Bangla title");
    assert_eq!(got.use_count, 1);
    assert!(got.last_used_at.is_some());
    assert_eq!(
        got.action,
        PushAction::WebUrl("https://example.com/eid".into())
    );
    assert_eq!(got.title.exact("bn"), Some("ঈদ অফার"));
    assert!(deleted);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn the_push_inbox_follows_the_user_and_remembers_reads(pool: PgPool) {
    use app_core::locale::Localized;
    use app_domain::{
        app_status::Platform,
        devices::{DeviceCheckIn, DeviceRepository},
        push::{
            Audience, AudienceUser, InboxReader, Push, PushAction, PushRepository, PushStats,
            PushStatus, SendResult, unread,
        },
        users::{AppUser, account::AccountRepository},
    };
    use app_infrastructure::postgres::{PgAccountRepository, PgDeviceRepository, PgPushRepository};

    let pushes = PgPushRepository::new(pool.clone());
    let devices = PgDeviceRepository::new(pool.clone());
    let accounts = PgAccountRepository::new(pool);
    let user = |email: &str| AppUser {
        id: Uuid::now_v7(),
        email: email.into(),
        name: None,
        status: UserStatus::Active,
        created_at: now(),
        last_sign_in_at: None,
    };
    let (ada, bob) = (user("ada@example.com"), user("bob@example.com"));
    accounts.create(&ada, None).await.unwrap();
    accounts.create(&bob, None).await.unwrap();
    let check_in = |installation_id: Uuid| DeviceCheckIn {
        installation_id,
        platform: Platform::Android,
        app_version: "1.0.0".into(),
        build: 1,
        os_version: None,
        model: None,
        locale: None,
        push_token: Some(format!("token-{installation_id}")),
        test_build: false,
    };
    let (phone, tablet) = (Uuid::now_v7(), Uuid::now_v7());
    for installation in [phone, tablet] {
        devices
            .check_in(&check_in(installation), Some(ada.id), now())
            .await
            .unwrap();
    }
    let push = |audience| Push {
        id: Uuid::now_v7(),
        title: Localized::new().with("en", "Hello"),
        body: Localized::new().with("en", "Text"),
        image_url: None,
        action: PushAction::Inbox,
        audience,
        status: PushStatus::Sending,
        scheduled_at: None,
        sent_at: None,
        finished_at: None,
        last_error: None,
        stats: PushStats::default(),
        revision: 1,
        created_at: now(),
        created_by: None,
        updated_at: now(),
        updated_by: None,
    };
    let everyone = push(Audience::default());
    let personal = push(Audience {
        user: Some(AudienceUser {
            id: ada.id,
            email: ada.email.clone(),
        }),
        ..Audience::default()
    });
    for (push, minutes) in [(&everyone, 0), (&personal, 1)] {
        let at = now() + Duration::minutes(minutes);
        pushes.insert(push).await.unwrap();
        assert_eq!(pushes.choose_recipients(push, at).await.unwrap(), 2);
        let results: Vec<_> = pushes
            .pending_recipients(push.id, 10)
            .await
            .unwrap()
            .into_iter()
            .map(|recipient| (recipient, SendResult::Sent))
            .collect();
        pushes.record_results(&results, at).await.unwrap();
    }
    devices
        .check_in(&check_in(phone), Some(bob.id), now())
        .await
        .unwrap();

    let adas = InboxReader {
        installation_id: Some(tablet),
        user_id: Some(ada.id),
    };
    let bobs = InboxReader {
        installation_id: Some(phone),
        user_id: Some(bob.id),
    };
    let ada_list = pushes.inbox(&adas, 30).await.unwrap();
    let newest = pushes.inbox(&adas, 1).await.unwrap();
    let bob_list = pushes.inbox(&bobs, 30).await.unwrap();
    pushes
        .mark_read(&bobs, Some(&[personal.id]), now())
        .await
        .unwrap();
    let untouched = unread(&pushes.inbox(&adas, 30).await.unwrap());
    pushes
        .mark_read(&adas, Some(&[personal.id]), now())
        .await
        .unwrap();
    let after_one = pushes.inbox(&adas, 30).await.unwrap();
    pushes.mark_read(&adas, None, now()).await.unwrap();
    let after_all = unread(&pushes.inbox(&adas, 30).await.unwrap());
    let stats = pushes.get(personal.id).await.unwrap().unwrap().stats;

    let ids = |items: &[app_domain::push::InboxItem]| -> Vec<Uuid> {
        items.iter().map(|item| item.push_id).collect()
    };
    assert_eq!(ids(&ada_list), [personal.id, everyone.id]);
    assert_eq!(ids(&newest), [personal.id]);
    assert_eq!(ids(&bob_list), [everyone.id], "not Ada's own message");
    assert_eq!(untouched, 2, "Bob can't read Ada's message for her");
    assert_eq!(unread(&after_one), 1);
    assert!(after_one[0].read_at.is_some());
    assert_eq!(after_all, 0);
    assert_eq!(stats.total.opened, 0, "reading is not a tap");
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn email_texts_are_saved_by_revision_and_can_be_built_in(pool: PgPool) {
    use app_core::locale::Localized;
    use app_domain::emails::{EmailTemplateRepository, SavedEmail};
    use app_infrastructure::postgres::PgEmailTemplateRepository;

    let emails = PgEmailTemplateRepository::new(pool);
    let first = SavedEmail {
        key: "app.welcome".into(),
        text: Some((
            Localized::new().with("en", "Hi").with("bn", "স্বাগতম"),
            Localized::new().with("en", "Text"),
        )),
        enabled: true,
        revision: 1,
        updated_at: now(),
        updated_by: None,
    };
    let built_in = SavedEmail {
        text: None,
        enabled: false,
        revision: 2,
        ..first.clone()
    };

    assert!(emails.save(&first).await.unwrap());
    let stored = emails.get("app.welcome").await.unwrap();
    let stale = emails.save(&first).await.unwrap();
    assert!(emails.save(&built_in).await.unwrap());

    assert_eq!(stored, Some(first));
    assert!(!stale, "revision 1 was already saved");
    assert_eq!(emails.all().await.unwrap(), [built_in]);
    assert_eq!(emails.get("app.nope").await.unwrap(), None);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn feedback_round_trips_filters_notes_and_finds_orphans(pool: PgPool) {
    use app_domain::{
        feedback::{
            Feedback, FeedbackCategory, FeedbackDevice, FeedbackFilter, FeedbackNote,
            FeedbackRepository, FeedbackSource, FeedbackStatus,
        },
        users::{AppUser, account::AccountRepository},
    };
    use app_infrastructure::postgres::{PgAccountRepository, PgFeedbackRepository};

    let repository = PgFeedbackRepository::new(pool.clone());
    let accounts = PgAccountRepository::new(pool);
    let user = AppUser {
        id: Uuid::now_v7(),
        email: "ada@example.com".into(),
        name: None,
        status: UserStatus::Active,
        created_at: now(),
        last_sign_in_at: None,
    };
    accounts.create(&user, None).await.unwrap();
    let crash = Feedback {
        id: Uuid::now_v7(),
        source: FeedbackSource::App,
        category: FeedbackCategory::Bug,
        status: FeedbackStatus::New,
        message: "It crashes at 100%.".into(),
        reply_email: None,
        from_account: true,
        user_id: Some(user.id),
        user_email: Some(user.email.clone()),
        installation_id: Some(Uuid::now_v7()),
        device: FeedbackDevice {
            platform: Some(Platform::Android),
            app_version: Some("1.2.0".into()),
            build: Some(12),
            os_version: Some("15".into()),
            model: Some("Pixel 9".into()),
            locale: Some("bn-BD".into()),
        },
        screenshot_id: None,
        created_at: now(),
        status_changed_at: None,
        status_changed_by: None,
    };
    let praise = Feedback {
        id: Uuid::now_v7(),
        source: FeedbackSource::Website,
        category: FeedbackCategory::Praise,
        message: "Lovely app".into(),
        reply_email: Some("lin@example.com".into()),
        from_account: false,
        user_id: None,
        user_email: None,
        installation_id: None,
        device: FeedbackDevice::default(),
        created_at: now() + Duration::minutes(1),
        ..crash.clone()
    };
    let note = FeedbackNote {
        id: Uuid::now_v7(),
        author: "owner@example.com".into(),
        text: "Seen on tablets".into(),
        created_at: now(),
    };
    let found = async |filter: FeedbackFilter| -> Vec<Uuid> {
        let page = repository
            .list(&filter, &PageRequest::first(10))
            .await
            .unwrap();
        page.items.iter().map(|item| item.id).collect()
    };
    let search = |text: &str| FeedbackFilter {
        search: Some(text.into()),
        ..FeedbackFilter::default()
    };

    repository.insert(&crash).await.unwrap();
    repository.insert(&praise).await.unwrap();
    let stored = [
        repository.get(crash.id).await.unwrap(),
        repository.get(praise.id).await.unwrap(),
    ];
    let noted = repository.add_note(crash.id, &note).await.unwrap();
    let no_feedback = FeedbackNote {
        id: Uuid::now_v7(),
        ..note.clone()
    };
    let note_on_missing = repository
        .add_note(Uuid::now_v7(), &no_feedback)
        .await
        .unwrap();
    let moved = repository
        .set_status(
            crash.id,
            FeedbackStatus::InProgress,
            now(),
            "owner@example.com",
        )
        .await
        .unwrap();
    let first_page = repository
        .list(&FeedbackFilter::default(), &PageRequest::first(1))
        .await
        .unwrap();

    assert_eq!(stored, [Some(crash.clone()), Some(praise.clone())]);
    assert!(noted && !note_on_missing && moved);
    assert_eq!(repository.notes(crash.id).await.unwrap(), [note]);
    assert_eq!(first_page.items[0].id, praise.id, "newest first");
    assert!(first_page.next_cursor.is_some());
    for text in ["100%", "ADA@", "pixel", "1.2.0", "tablets"] {
        assert_eq!(found(search(text)).await, [crash.id], "{text}");
    }
    assert_eq!(found(search("lin@")).await, [praise.id]);
    let in_progress_bugs = FeedbackFilter {
        status: Some(FeedbackStatus::InProgress),
        category: Some(FeedbackCategory::Bug),
        search: None,
    };
    assert_eq!(found(in_progress_bugs).await, [crash.id]);
    let mut counts = repository.counts().await.unwrap();
    counts.sort_by_key(|(status, _)| status.as_str());
    assert_eq!(
        counts,
        [(FeedbackStatus::InProgress, 1), (FeedbackStatus::New, 1)]
    );

    assert_eq!(repository.orphans(10).await.unwrap(), []);
    accounts.delete(user.id).await.unwrap();
    let orphans = repository.orphans(10).await.unwrap();
    assert_eq!(orphans.len(), 1);
    assert_eq!((orphans[0].id, orphans[0].user_id), (crash.id, None));
    assert!(repository.delete(crash.id).await.unwrap());
    assert!(!repository.delete(crash.id).await.unwrap());
    assert_eq!(repository.notes(crash.id).await.unwrap(), []);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn app_errors_are_grouped_counted_and_cleaned(pool: PgPool) {
    use app_domain::app_errors::{
        AppErrorRepository, ErrorFilter, ErrorInput, ErrorStatus, MAX_SAMPLES, SpikeQuery,
    };
    use app_infrastructure::postgres::PgAppErrorRepository;
    use chrono::Duration;

    let repository = PgAppErrorRepository::new(pool);
    let start = now();
    let report = |message: &str, version: &str| {
        ErrorInput {
            platform: "android".into(),
            app_version: version.into(),
            build: Some(12),
            model: Some("Pixel 9".into()),
            tag: Some("profile".into()),
            message: message.into(),
            exception_class: Some("IllegalStateException".into()),
            screen: Some("profile".into()),
            ..ErrorInput::default()
        }
        .clean(start)
        .unwrap()
    };
    let page = PageRequest::from_query(Some(1), None).unwrap();
    let by = |search: &str| ErrorFilter {
        search: Some(search.into()),
        platform: Some(Platform::Android),
        ..ErrorFilter::default()
    };
    let week_ago = start - Duration::days(7);

    // Grouping, counts, the sample limit and the group limit.
    let save = report("100% of saves failed", "1.0");
    for _ in 0..=MAX_SAMPLES {
        assert!(repository.record(&save, start, 2).await.unwrap());
    }
    let load = report("load failed", "1.0");
    let later = start + Duration::minutes(1);
    assert!(repository.record(&load, later, 2).await.unwrap());
    let third = report("a third", "1.0");
    assert!(!repository.record(&third, start, 2).await.unwrap());

    let first = repository
        .list(&ErrorFilter::default(), &page, week_ago)
        .await
        .unwrap();
    assert_eq!(first.items[0].message, "load failed");
    let next = PageRequest::from_query(Some(1), first.next_cursor.as_deref()).unwrap();
    let group = repository
        .list(&by("100%"), &next, week_ago)
        .await
        .unwrap()
        .items
        .remove(0);
    assert_eq!((group.total, group.recent), (21, 21));
    assert_eq!(group.platforms, [Platform::Android]);
    let samples = repository.samples(group.id).await.unwrap();
    assert_eq!(samples.len(), MAX_SAMPLES);
    assert_eq!(samples[0].report, save);
    let counts = repository.counts(group.id, week_ago).await.unwrap();
    assert_eq!((counts.len(), counts[0].count), (1, 21));
    assert_eq!(counts[0].day, start.date_naive());

    // Spikes: alerted once, and not when that is the usual rate.
    let spike = SpikeQuery {
        since: start - Duration::hours(1),
        usual_since: start - Duration::hours(1) - Duration::days(7),
        threshold: 21,
        factor: 3,
        alerted_before: start,
        limit: 10,
    };
    let spiking = repository.spiking(&spike).await.unwrap();
    assert_eq!((spiking.len(), spiking[0].1), (1, 21));
    let usual = SpikeQuery {
        since: start + Duration::hours(1),
        usual_since: start - Duration::hours(1),
        threshold: 1,
        ..spike
    };
    let soon = start + Duration::hours(2);
    assert!(repository.record(&load, soon, 2).await.unwrap());
    assert_eq!(repository.spiking(&usual).await.unwrap().len(), 0);
    repository.mark_alerted(&[group.id], start).await.unwrap();
    assert_eq!(repository.spiking(&spike).await.unwrap(), []);

    // Resolved: the old version only counts, a new one opens it again.
    let set = repository.set_status(group.id, ErrorStatus::Resolved, later, "dev@example.com");
    assert!(set.await.unwrap());
    let old = repository.record(&save, soon, 2).await.unwrap();
    let status = repository.get(group.id, week_ago).await.unwrap().unwrap();
    assert!(old && status.status == ErrorStatus::Resolved);
    let newer = report("100% of saves failed", "1.1");
    assert!(repository.record(&newer, soon, 2).await.unwrap());
    let opened = repository.get(group.id, week_ago).await.unwrap().unwrap();
    assert_eq!(opened.status, ErrorStatus::Open);
    assert_eq!(opened.status_changed_by, None);

    let totals = repository.totals(week_ago).await.unwrap();
    assert_eq!((totals.errors, totals.new_groups), (25, 2));
    assert_eq!(totals.by_status, [2, 0, 0]);
    let top = repository.top(week_ago, 1).await.unwrap();
    assert_eq!((top[0].id, top[0].recent), (group.id, 23));

    // Old counts go, groups still seen stay; deleting removes everything.
    let cutoff = start + Duration::hours(1);
    assert_eq!(repository.delete_before(cutoff).await.unwrap(), 0);
    assert_eq!(repository.totals(week_ago).await.unwrap().errors, 3);
    assert!(repository.delete(group.id).await.unwrap());
    assert_eq!(repository.samples(group.id).await.unwrap(), []);
    let everything = soon + Duration::hours(1);
    assert_eq!(repository.delete_before(everything).await.unwrap(), 1);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn server_errors_are_grouped_found_by_request_and_cleaned(pool: PgPool) {
    use app_domain::{
        server_errors::{
            CapturedError, MAX_SAMPLES, ServerErrorFilter, ServerErrorReport,
            ServerErrorRepository, ServerErrorSource,
        },
        shared::ErrorStatus,
    };
    use app_infrastructure::postgres::PgServerErrorRepository;
    use chrono::Duration;

    let repository = PgServerErrorRepository::new(pool);
    let start = now();
    let request = Uuid::now_v7();
    let report = |error: &str, minutes: i64| -> ServerErrorReport {
        CapturedError {
            occurred_at: start + Duration::minutes(minutes),
            source: ServerErrorSource::Request,
            place: Some("GET /admin/users/{user_id}".into()),
            request_id: Some(request),
            event: "request failed".into(),
            error: Some(error.into()),
            file: "crates/web/src/http/error.rs".into(),
            line: Some(22),
            context: "attempt=1".into(),
            panic: true,
            backtrace: Some("0: main".into()),
        }
        .clean()
    };
    let filter = ServerErrorFilter::default;
    let page = PageRequest::from_query(Some(1), None).unwrap();
    let week_ago = start - Duration::days(7);

    // A burst is one group, with all counted and the newest kept.
    let burst: Vec<_> = (0..25).map(|_| report("100% of rows gone", 0)).collect();
    assert!(repository.record(&burst, 2).await.unwrap());
    assert!(repository.record(&[report("timeout", 1)], 2).await.unwrap());
    assert!(!repository.record(&[report("third", 1)], 2).await.unwrap());

    let first = repository.list(&filter(), &page, week_ago).await.unwrap();
    assert_eq!(first.items[0].message, "timeout");
    let next = PageRequest::from_query(Some(1), first.next_cursor.as_deref()).unwrap();
    let by_text = filter().searching("100%");
    let found = repository.list(&by_text, &next, week_ago).await.unwrap();
    let group = &found.items[0];
    assert_eq!((group.total, group.recent, group.panic), (25, 25, true));
    let samples = repository.samples(group.id).await.unwrap();
    assert_eq!(samples.len(), MAX_SAMPLES);
    assert_eq!(samples[0].request_id, Some(request));
    assert_eq!(samples[0].location, "crates/web/src/http/error.rs:22");
    let days = repository.days(group.id, week_ago).await.unwrap();
    assert_eq!(days, [(start.date_naive(), 25)]);

    // By request, and with a source that has none.
    let many = PageRequest::from_query(None, None).unwrap();
    let by_request = filter().searching(&request.to_string());
    let of_request = repository.list(&by_request, &many, week_ago).await.unwrap();
    assert_eq!(of_request.items.len(), 2);
    let of_jobs = ServerErrorFilter {
        source: Some(ServerErrorSource::Job),
        ..filter()
    };
    let of_jobs = repository.list(&of_jobs, &many, week_ago).await.unwrap();
    assert_eq!(of_jobs.items, []);

    // Resolved: a late report from before keeps it closed, a new one opens it.
    let resolved = start + Duration::minutes(5);
    let set = repository.set_status(group.id, ErrorStatus::Resolved, resolved, "dev@example.com");
    assert!(set.await.unwrap());
    for (minutes, status) in [(4, ErrorStatus::Resolved), (6, ErrorStatus::Open)] {
        let again = [report("100% of rows gone", minutes)];
        assert!(repository.record(&again, 2).await.unwrap());
        let stored = repository.get(group.id, week_ago).await.unwrap().unwrap();
        assert_eq!(stored.status, status);
    }
    let totals = repository.totals(week_ago).await.unwrap();
    assert_eq!((totals.errors, totals.new_groups), (28, 2));
    assert_eq!(totals.by_status, [2, 0, 0]);

    // Only the group not seen since the cutoff goes.
    let cutoff = start + Duration::minutes(2);
    assert_eq!(repository.delete_before(cutoff).await.unwrap(), 1);
    assert!(repository.delete(group.id).await.unwrap());
    assert_eq!(repository.samples(group.id).await.unwrap(), []);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn outgoing_calls_are_counted_listed_and_cleaned(pool: PgPool) {
    use app_domain::outgoing_calls::{
        CallFilter, CallRecorder, FinishedCall, Operation, OutgoingCallRepository, Provider,
    };
    use app_infrastructure::postgres::PgOutgoingCallRepository;
    use chrono::Duration;

    let repository = PgOutgoingCallRepository::new(pool);
    let recorder = CallRecorder::default();
    let start = now();
    let request = Uuid::now_v7();
    let call = |operation, minutes: i64, duration_ms, error: Option<&str>| {
        recorder.record(FinishedCall {
            operation,
            started_at: start + Duration::minutes(minutes),
            duration_ms,
            status: error.map(|_| 550),
            error: error.map(str::to_owned),
            place: Some("POST /auth/login".into()),
            request_id: Some(request),
        });
    };
    let week_ago = start - Duration::days(7);

    // Two saves add up; the successful push is only counted.
    call(Operation::PushSend, 0, 100, None);
    call(Operation::EmailSend, 1, 300, Some("mailbox 100% full"));
    repository.save(&recorder.take()).await.unwrap();
    call(Operation::PushSend, 0, 500, None);
    call(Operation::EmailSend, 2, 200, None);
    repository.save(&recorder.take()).await.unwrap();

    let stats = repository.stats(week_ago).await.unwrap();
    assert_eq!(stats.len(), 2);
    let (push, email) = (stats[0], stats[1]);
    assert_eq!(push.operation, Operation::PushSend);
    assert_eq!((push.tally.calls, push.tally.average_ms()), (2, 300));
    assert_eq!((email.tally.failures, email.tally.slowest_ms), (1, 300));

    // Pages, then each filter.
    let page = PageRequest::from_query(Some(1), None).unwrap();
    let all = CallFilter::default;
    let first = repository.list(&all(), &page).await.unwrap();
    assert_eq!(first.items[0].duration_ms, 200);
    let next = PageRequest::from_query(Some(1), first.next_cursor.as_deref()).unwrap();
    let second = repository.list(&all(), &next).await.unwrap();
    assert_eq!(second.items[0].status, Some(550));
    assert_eq!(second.items[0].place.as_deref(), Some("POST /auth/login"));
    assert_eq!(second.next_cursor, None);
    let many = PageRequest::default();
    let of = |provider| CallFilter {
        provider: Some(provider),
        ..all()
    };
    let failed = CallFilter {
        failed_only: true,
        ..all()
    };
    for (filter, found) in [
        (of(Provider::Email), 2),
        (of(Provider::Storage), 0),
        (failed, 1),
        (all().searching("100%"), 1),
        (all().searching(&request.to_string()), 2),
        (all().searching(&Uuid::now_v7().to_string()), 0),
    ] {
        let calls = repository.list(&filter, &many).await.unwrap().items;
        assert_eq!(calls.len(), found, "{filter:?}");
    }

    let cutoff = start + Duration::seconds(90);
    assert_eq!(repository.delete_before(cutoff).await.unwrap(), 1);
    let everything = start + Duration::hours(2);
    assert_eq!(repository.delete_before(everything).await.unwrap(), 1);
    assert_eq!(repository.stats(week_ago).await.unwrap(), []);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn app_events_are_counted_per_day_and_installs_once(pool: PgPool) {
    use app_domain::{
        app_analytics::{AppAnalyticsRepository, EventBatch, EventInput, EventKind},
        app_status::Platform,
    };
    use app_infrastructure::postgres::PgAppAnalyticsRepository;
    use chrono::Days;

    let repository = PgAppAnalyticsRepository::new(pool);
    let today = now().date_naive();
    let yesterday = today - Days::new(1);
    let event = |name: &str, screen: &str, element: &str| EventInput {
        name: name.into(),
        screen: Some(screen.into()),
        element: Some(element.into()),
    };
    let home = || event("screen_view", "home", "");
    let batch =
        |platform, version: &str, id, events: &[_]| EventBatch::new(platform, version, id, events);
    let ada = Some(Uuid::now_v7());
    let bob = Some(Uuid::now_v7());

    for (batch, day) in [
        (batch(Platform::Android, "1.0", ada, &[home()]), yesterday),
        // Updated during the day, and sent twice.
        (batch(Platform::Android, "1.0", ada, &[home()]), today),
        (
            batch(
                Platform::Android,
                "1.1",
                ada,
                &[home(), home(), event("ui_click", "home", "save")],
            ),
            today,
        ),
        (
            batch(
                Platform::Ios,
                "1.1",
                bob,
                &[
                    event("order_paid", "", ""),
                    event("screen_view", "cart", ""),
                ],
            ),
            today,
        ),
        (batch(Platform::Web, "1.1", None, &[home()]), today),
    ] {
        repository.record(&batch, day, 100).await.unwrap();
    }

    assert_eq!(repository.active(yesterday, None).await.unwrap(), 2);
    assert_eq!(
        repository.active_per_day(yesterday, None).await.unwrap(),
        [(yesterday, 1), (today, 2)]
    );
    let ios = Some(Platform::Ios);
    assert_eq!(repository.active(yesterday, ios).await.unwrap(), 1);
    let versions = repository.versions(yesterday, None).await.unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions.iter().all(|row| row.app_version == "1.1"));

    let top = |kind| repository.top(kind, yesterday, None, 10);
    let screens = top(EventKind::ScreenView).await.unwrap();
    assert_eq!(
        (screens[0].key.screen.as_str(), screens[0].count),
        ("home", 5)
    );
    assert_eq!(screens.len(), 2);
    assert_eq!(top(EventKind::Click).await.unwrap()[0].key.element, "save");
    assert_eq!(
        top(EventKind::Business).await.unwrap()[0].key.name,
        "order_paid"
    );
    for (kind, total) in [(EventKind::ScreenView, 1), (EventKind::Click, 0)] {
        let found = repository.total(kind, yesterday, ios).await.unwrap();
        assert_eq!(found, total, "{kind:?}");
    }

    // A full day still counts what it knows, and nothing new.
    let known_and_new = batch(
        Platform::Android,
        "1.1",
        ada,
        &[home(), event("made_up", "", "")],
    );
    repository.record(&known_and_new, today, 1).await.unwrap();
    assert_eq!(top(EventKind::ScreenView).await.unwrap()[0].count, 6);
    assert_eq!(top(EventKind::Business).await.unwrap().len(), 1);

    assert_eq!(repository.delete_before(today).await.unwrap(), 2);
    assert_eq!(repository.active(yesterday, None).await.unwrap(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn web_counts_add_up_and_made_up_names_are_stopped(pool: PgPool) {
    use app_domain::web_analytics::{WebAnalyticsRepository, WebCounts, WebKind};
    use app_infrastructure::postgres::PgWebAnalyticsRepository;
    use chrono::Days;

    let repository = PgWebAnalyticsRepository::new(pool);
    let today = now().date_naive();
    let yesterday = today - Days::new(1);
    let counts = |rows: &[(chrono::NaiveDate, WebKind, &str, u64)]| {
        WebCounts(
            rows.iter()
                .map(|(day, kind, name, count)| ((*day, *kind, (*name).to_owned()), *count))
                .collect(),
        )
    };

    for kind in WebKind::ALL {
        let first = counts(&[(yesterday, kind, "a", 1), (today, kind, "a", 2)]);
        repository.save(&first, 10).await.unwrap();
    }
    let more = counts(&[
        (today, WebKind::Source, "a", 1),
        (today, WebKind::Source, "b", 9),
    ]);
    repository.save(&more, 10).await.unwrap();
    // Today has two sources now: only those are counted further. Other
    // kinds still have room.
    let full = counts(&[
        (today, WebKind::Source, "a", 1),
        (today, WebKind::Source, "c", 50),
        (today, WebKind::View, "c", 1),
    ]);
    repository.save(&full, 2).await.unwrap();

    let top = |kind, limit| repository.top(kind, yesterday, limit);
    assert_eq!(
        top(WebKind::Source, 10).await.unwrap(),
        [("b".to_owned(), 9), ("a".to_owned(), 5)]
    );
    assert_eq!(top(WebKind::View, 1).await.unwrap(), [("a".to_owned(), 3)]);
    assert_eq!(
        repository.per_day(WebKind::View, yesterday).await.unwrap(),
        [(yesterday, 1), (today, 3)]
    );
    assert_eq!(
        repository.per_day(WebKind::Visit, today).await.unwrap(),
        [(today, 2)]
    );

    assert_eq!(repository.delete_before(today).await.unwrap(), 5);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn sign_in_tries_are_listed_counted_and_forgotten(pool: PgPool) {
    use app_domain::{
        login_analytics::{
            Attempt, AttemptFilter, Audience, Device, Funnel, LoginAnalyticsRepository, Method,
            Outcome, ResultFilter, email_fingerprint,
        },
        shared::Email,
    };
    use app_infrastructure::postgres::PgLoginAnalyticsRepository;
    use chrono::Duration;

    let repository = PgLoginAnalyticsRepository::new(pool.clone());
    let start = now();
    let old_user = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO app_users (id, email, status) VALUES ($1, 'old@example.com', 'active')",
    )
    .bind(old_user)
    .execute(&pool)
    .await
    .unwrap();

    let tries = [
        (
            Audience::App,
            Method::EmailCode,
            Outcome::CodeSent,
            "new@example.com",
        ),
        (
            Audience::App,
            Method::EmailCode,
            Outcome::CodeSent,
            "new@example.com",
        ),
        (
            Audience::App,
            Method::EmailCode,
            Outcome::WrongDetails,
            "new@example.com",
        ),
        (
            Audience::App,
            Method::Google,
            Outcome::AccountCreated,
            "g@example.com",
        ),
        (
            Audience::App,
            Method::EmailCode,
            Outcome::CodeSent,
            "old@example.com",
        ),
        (
            Audience::App,
            Method::Password,
            Outcome::SignedIn,
            "old@example.com",
        ),
        (
            Audience::Admin,
            Method::Password,
            Outcome::SignedIn,
            "old@example.com",
        ),
    ];
    for (minute, (audience, method, outcome, email)) in (0..).zip(tries) {
        let email = Email::parse(email).unwrap();
        let attempt = Attempt {
            id: Uuid::now_v7(),
            at: start + Duration::minutes(minute),
            audience,
            method,
            outcome,
            email_hash: Some(email_fingerprint(&email)),
            email_hint: Some("x***@example.com".into()),
            user_id: None,
            ip: Some("203.0.113.7".into()),
            user_agent: Some("KMP/1.2.0".into()),
            device: Device::Android,
        };
        repository.insert(&attempt, Some(&email)).await.unwrap();
    }

    // Pages, then each filter.
    let page = PageRequest::from_query(Some(4), None).unwrap();
    let all = AttemptFilter::default;
    let first = repository.list(&all(), &page).await.unwrap();
    assert_eq!(first.items.len(), 4);
    assert_eq!(first.items[0].user_id, Some(old_user));
    assert_eq!(first.items[0].device, Device::Android);
    let next = PageRequest::from_query(Some(4), first.next_cursor.as_deref()).unwrap();
    let second = repository.list(&all(), &next).await.unwrap();
    assert_eq!((second.items.len(), second.next_cursor), (2, None));
    let admins = AttemptFilter {
        audience: Audience::Admin,
        ..all()
    };
    let of = |result| AttemptFilter { result, ..all() };
    let many = PageRequest::default();
    let admin_rows = repository.list(&admins, &many).await.unwrap().items;
    assert_eq!(admin_rows[0].user_id, None, "only app users are linked");
    for (filter, found) in [
        (admins, 1),
        (of(ResultFilter::SignedIn), 2),
        (of(ResultFilter::Failed), 1),
        (all().searching("OLD@example.com"), 2),
        (all().searching("203.0.113.7"), 6),
        (all().searching("203.0.113"), 0),
    ] {
        let rows = repository.list(&filter, &many).await.unwrap().items;
        assert_eq!(rows.len(), found, "{filter:?}");
    }

    let app = Audience::App;
    let days = repository.sign_ins_per_day(app, start).await.unwrap();
    assert_eq!(days.iter().map(|(_, count)| count).sum::<u64>(), 2);
    let tallies = repository.tallies(app, start).await.unwrap();
    assert_eq!(tallies.iter().map(|tally| tally.count).sum::<u64>(), 6);
    assert_eq!(tallies.len(), 4);
    let addresses = repository.failing_addresses(app, start, 5).await.unwrap();
    assert_eq!(addresses, [("203.0.113.7".to_owned(), 1)]);
    let expected = Funnel {
        started: 2,
        entered: 2,
        created: 1,
    };
    assert_eq!(repository.funnel(start).await.unwrap(), expected);

    // A deleted account takes its tries along, also those before it existed.
    sqlx::query("DELETE FROM app_users WHERE id = $1")
        .bind(old_user)
        .execute(&pool)
        .await
        .unwrap();
    let new = email_fingerprint(&Email::parse("new@example.com").unwrap());
    repository.delete_app_email(&new).await.unwrap();
    assert_eq!(repository.list(&all(), &many).await.unwrap().items.len(), 1);
    let later = start + Duration::days(1);
    assert_eq!(repository.delete_before(later).await.unwrap(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn a_captcha_is_used_once_and_forgotten_when_it_expired(pool: PgPool) {
    use app_domain::captcha::UsedCaptchas;
    use app_infrastructure::postgres::PgUsedCaptchas;
    use chrono::Duration;

    let used = PgUsedCaptchas::new(pool.clone());
    let start = now();
    let expires = start + Duration::minutes(20);
    let id = Uuid::new_v4();

    assert!(used.use_once(id, expires, start).await.unwrap());
    assert!(!used.use_once(id, expires, start).await.unwrap());

    let later = expires + Duration::minutes(1);
    let next = Uuid::new_v4();
    let next_expires = later + Duration::minutes(20);
    assert!(used.use_once(next, next_expires, later).await.unwrap());
    let left: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM used_captchas")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(left, [next]);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn api_callers_are_counted_listed_and_forgotten(pool: PgPool) {
    use app_domain::rate_limits::{
        BlockedTimes, CallCounts, CallTally, Caller, CallerKind, RateLimitRepository,
    };
    use app_infrastructure::postgres::PgRateLimitRepository;
    use chrono::{Duration, TimeZone, Utc};

    let repository = PgRateLimitRepository::new(pool);
    let hour = Utc.with_ymd_and_hms(2026, 12, 17, 23, 0, 0).unwrap();
    let address = Caller::address("203.0.113.7".parse().unwrap());
    let user = Caller::user(Uuid::from_u128(9));
    let counts = |hour, calls, blocked| {
        let tally = CallTally { calls, blocked };
        let mut counts = CallCounts::default();
        counts.traffic.insert(hour, tally);
        counts.add_caller(hour, &address, tally);
        counts.add_caller(hour, &user, tally);
        for (caller, route, minute) in [(&address, "GET /a", 5), (&user, "GET /b", 7)] {
            let times = BlockedTimes {
                times: blocked,
                last_at: hour + Duration::minutes(minute),
            };
            counts.add_blocked(hour, caller, route, times);
        }
        counts
    };
    repository.save(&counts(hour, 70, 3)).await.unwrap();
    repository.save(&counts(hour, 30, 2)).await.unwrap();
    let next = hour + Duration::hours(1);
    repository.save(&counts(next, 10, 1)).await.unwrap();

    let tally = |calls, blocked| CallTally { calls, blocked };
    let days = repository.days(hour).await.unwrap();
    let first = hour.date_naive();
    assert_eq!(
        days,
        [
            (first, tally(100, 5)),
            (first.succ_opt().unwrap(), tally(10, 1))
        ]
    );
    let top = repository.top_callers(CallerKind::Address, hour, 10);
    assert_eq!(top.await.unwrap(), [(address.clone(), tally(110, 6))]);

    let two = PageRequest::first(2);
    let page = repository.blocked(None, &two).await.unwrap();
    let times = |items: &[app_domain::rate_limits::BlockedCall]| -> Vec<u64> {
        items.iter().map(|row| row.times).collect()
    };
    assert_eq!(times(&page.items), [1, 1]);
    let rest = PageRequest::from_query(Some(2), page.next_cursor.as_deref()).unwrap();
    let rest = repository.blocked(None, &rest).await.unwrap();
    assert_eq!(times(&rest.items), [5, 5]);
    assert_eq!(rest.items[0].caller, user);

    repository.forget(&user).await.unwrap();
    let users = Some(CallerKind::User);
    assert_eq!(repository.blocked(users, &two).await.unwrap().items, []);
    assert_eq!(repository.delete_before(next).await.unwrap(), 3);
    let left = repository.blocked(None, &two).await.unwrap().items;
    assert_eq!((left.len(), left[0].times), (1, 1));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn the_database_and_the_job_queue_are_measured(pool: PgPool) {
    use app_domain::system_health::SystemHealthRepository;
    use app_infrastructure::postgres::PgSystemHealthRepository;
    use chrono::{Duration, Utc};

    let now = Utc::now();
    let at = |minutes| now + Duration::minutes(minutes);
    for (status, run_at, finished_at) in [
        ("queued", at(-9), None),
        ("queued", at(-2), None),
        ("queued", at(30), None),
        ("running", at(-1), None),
        ("dead", at(-60), Some(at(-60))),
        ("dead", at(-3_000), Some(at(-3_000))),
        ("succeeded", at(-60), Some(at(-60))),
    ] {
        sqlx::query(
            "INSERT INTO jobs (id, kind, status, max_attempts, run_at, created_at, finished_at) \
             VALUES ($1, 'push.send', $2, 3, $3, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(status)
        .bind(run_at)
        .bind(finished_at)
        .execute(&pool)
        .await
        .unwrap();
    }
    let repository = PgSystemHealthRepository::new(pool);

    let queue = repository.queue(now).await.unwrap();
    let counts = (queue.due, queue.later, queue.running, queue.failed_today);
    assert_eq!(counts, (2, 1, 1, 1));
    let oldest = queue.oldest_due_at.unwrap();
    assert!((oldest - at(-9)).num_seconds().abs() < 1);

    let database = repository.database().await.unwrap();
    assert!(database.size_bytes > 0 && database.migration >= 20_260_101_000_036);
    assert!(
        database
            .version
            .starts_with(|first: char| first.is_ascii_digit())
    );
    assert!(database.pool.max > 0 && database.pool.open <= database.pool.max);
    assert!(database.connections > 0 && database.max_connections > database.connections);
    let sizes: Vec<_> = database.tables.iter().map(|table| table.bytes).collect();
    assert!(sizes.is_sorted_by(|a, b| a >= b));
    assert!(database.tables.iter().any(|table| table.name == "jobs"));
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL) and pg_dump (PG_DUMP)"]
async fn backups_are_made_listed_and_expire(pool: PgPool) {
    use std::sync::Arc;

    use app_core::config::{Secret, StorageConfig};
    use app_domain::{
        backups::{Backup, BackupRepository, BackupState, BackupStore},
        system_health::SystemHealthRepository,
    };
    use app_infrastructure::{
        backups::PgDumpBackups,
        postgres::{PgBackupRepository, PgSystemHealthRepository},
        storage::ObjectFileStorage,
    };
    use chrono::{Duration, Timelike, Utc};

    // This test's own database, on the server of DATABASE_URL.
    let name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let server = std::env::var("DATABASE_URL").unwrap();
    let url = format!("{}/{name}", server.rsplit_once('/').unwrap().0);
    // Without PostgreSQL on this computer: the one in Docker.
    let program = std::env::var("PG_DUMP").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../docker/pg_dump.sh").to_owned()
    });
    let dir = std::env::temp_dir().join(format!("backups-{name}"));
    let config = StorageConfig::Local {
        dir: dir.display().to_string(),
    };
    let storage = ObjectFileStorage::from_config(&config, &Arc::default()).unwrap();
    let store = PgDumpBackups::new(storage, &program, &Secret::new(url)).unwrap();
    let repository = PgBackupRepository::new(pool.clone());

    let now = Utc::now().with_nanosecond(0).unwrap();
    let at = |days| now - Duration::days(days);
    let mut made = Vec::new();
    for days in [40, 30, 20, 0] {
        let backup = Backup::start(at(days));
        repository.insert(&backup).await.unwrap();
        made.push(backup);
    }
    let size_bytes = store.create(&made[1].key).await.unwrap();
    let start = store.read(&made[1].key, 0, 5).await.unwrap();
    assert_eq!(start, b"PGDMP", "what pg_restore reads");
    let done = BackupState::Done {
        finished_at: at(30),
        size_bytes,
    };
    for backup in &made[..2] {
        repository.set_state(backup.id, &done).await.unwrap();
    }
    repository
        .fail_unfinished(at(1), now, "stopped")
        .await
        .unwrap();

    let found = repository.find(made[1].id).await.unwrap().unwrap();
    assert_eq!((found.state, &found.key), (done, &made[1].key));
    let page = repository.list(&PageRequest::first(3)).await.unwrap();
    let ids = |backups: &[Backup]| backups.iter().map(|backup| backup.id).collect::<Vec<_>>();
    assert_eq!(ids(&page.items), [made[3].id, made[2].id, made[1].id]);
    assert!(page.next_cursor.is_some());
    assert!(matches!(page.items[0].state, BackupState::Running));
    assert!(matches!(page.items[1].state, BackupState::Failed { .. }));

    let expired = repository.expired(at(10)).await.unwrap();
    assert_eq!(
        ids(&expired),
        [made[0].id, made[2].id],
        "not the newest done"
    );
    repository.delete(made[0].id).await.unwrap();
    assert_eq!(repository.find(made[0].id).await.unwrap(), None);

    let health = PgSystemHealthRepository::new(pool);
    let backups = health.backups().await.unwrap();
    assert_eq!(
        (backups.last_at, backups.is_scheduled),
        (Some(at(30)), false)
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn app_users_change_their_profile(pool: PgPool) {
    use app_domain::{
        files::{FileRepository, StoredFile, Uploader, Visibility},
        users::{
            AppUser,
            account::{AccountRepository, AppTokenRepository, TokenPair},
        },
    };
    use app_infrastructure::postgres::{PgAccountRepository, PgAppTokenRepository};

    let accounts = PgAccountRepository::new(pool.clone());
    let tokens = PgAppTokenRepository::new(pool.clone());
    let files = PgFileRepository::new(pool.clone());
    let user = |email: &str| AppUser {
        id: Uuid::now_v7(),
        email: email.into(),
        name: None,
        status: UserStatus::Active,
        created_at: now(),
        last_sign_in_at: None,
    };
    let ada = user("ada@example.com");
    let other = user("other@example.com");
    accounts.create(&ada, None).await.unwrap();
    accounts.create(&other, None).await.unwrap();

    accounts.update_name(ada.id, Some("Ada")).await.unwrap();
    accounts.update_password(ada.id, "hash 2").await.unwrap();
    accounts
        .update_email(ada.id, "new@example.com")
        .await
        .unwrap();
    let taken = accounts.update_email(ada.id, "other@example.com").await;
    let found = accounts
        .find_credentials_by_id(ada.id)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(found.user.name.as_deref(), Some("Ada"));
    assert_eq!(found.user.email, "new@example.com");
    assert_eq!(found.password_hash.as_deref(), Some("hash 2"));
    assert!(matches!(taken, Err(app_core::error::AppError::Conflict(_))));

    let file = |name: &str| {
        let id = Uuid::now_v7();
        StoredFile {
            id,
            key: format!("public/2026/12/{id}.png"),
            visibility: Visibility::Public,
            content_type: "image/png".into(),
            original_name: name.into(),
            size_bytes: 10,
            width: Some(1),
            height: Some(1),
            sha256: "a".repeat(64),
            uploaded_by: Uploader::AppUser(ada.id),
            created_at: now(),
        }
    };
    let (first, second) = (file("a.png"), file("b.png"));
    files.insert(&first).await.unwrap();
    files.insert(&second).await.unwrap();

    assert_eq!(
        accounts.set_photo(ada.id, Some(first.id)).await.unwrap(),
        None
    );
    assert_eq!(
        accounts.set_photo(ada.id, Some(second.id)).await.unwrap(),
        Some(first.id)
    );
    assert_eq!(accounts.photo(ada.id).await.unwrap(), Some(second.id));
    files.delete(second.id).await.unwrap();
    assert_eq!(accounts.photo(ada.id).await.unwrap(), None);

    let pair = |family_id: Uuid, seed: u8| TokenPair {
        id: Uuid::now_v7(),
        user_id: ada.id,
        family_id,
        access_hash: [seed; 32],
        refresh_hash: [seed + 1; 32],
        access_expires_at: now() + Duration::minutes(15),
        refresh_expires_at: now() + Duration::days(30),
        created_at: now(),
        used_at: None,
        revoked_at: None,
    };
    let (here, elsewhere) = (Uuid::now_v7(), Uuid::now_v7());
    tokens.insert(&pair(here, 10)).await.unwrap();
    tokens.insert(&pair(elsewhere, 20)).await.unwrap();
    tokens
        .revoke_user_except(ada.id, here, now())
        .await
        .unwrap();

    assert!(
        tokens
            .find_by_access(&[10; 32], now())
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        tokens
            .find_by_access(&[20; 32], now())
            .await
            .unwrap()
            .is_none()
    );
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (DATABASE_URL)"]
async fn a_picture_in_a_landing_detail_row_is_in_use(pool: PgPool) {
    use app_domain::media::{MediaUsage, UsedIn};
    use app_infrastructure::postgres::PgMediaUsage;

    let usage = PgMediaUsage::new(pool.clone(), "en");
    let path = "/files/public/2026/12/0193e2a0-0000-7000-8000-0000000000d1.png";
    sqlx::query(
        "INSERT INTO landing_page (content, revision, updated_at)
         VALUES (jsonb_build_object(
                     'details', jsonb_build_array(jsonb_build_object(
                         'title', jsonb_build_object('en', 'Row'),
                         'image_url', $1::text
                     ))
                 ), 1, now())",
    )
    .bind(path)
    .execute(&pool)
    .await
    .unwrap();

    let uses = usage.uses_of(path).await.unwrap();
    let elsewhere = usage
        .uses_of("/files/public/2026/12/0193e2a0-0000-7000-8000-0000000000d2.png")
        .await
        .unwrap();

    let kinds: Vec<UsedIn> = uses.into_iter().map(|u| u.used_in).collect();
    assert_eq!(
        kinds,
        [UsedIn::Landing],
        "it can't be deleted while the page shows it"
    );
    assert_eq!(elsewhere, []);
}
