use std::time::Duration;

use app_core::config::Config;
use sqlx::{PgPool, postgres::PgPoolOptions};

pub use sqlx::PgPool as Pool;

/// Opens the connection pool. Fails fast when the database is unreachable.
pub async fn connect(config: &Config) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(config.database_max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(config.database_url.expose())
        .await
}

/// Applies the plain `.sql` files in `backend/rust-topcoat/migrations`.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("../../migrations").run(pool).await
}

/// `true` when the database answers a trivial query.
pub async fn ping(pool: &PgPool) -> bool {
    sqlx::query("SELECT 1").execute(pool).await.is_ok()
}
