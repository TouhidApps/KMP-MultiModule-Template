//! [`BackupStore`]: runs `pg_dump` and sends its output straight to the file
//! storage, so a backup needs neither memory nor disk space on the server.

use std::{process::Stdio, time::Duration};

use app_core::{
    config::Secret,
    error::{AppError, AppResult},
};
use app_domain::{
    backups::BackupStore, files::FileStorage, outgoing_calls::Operation, shared::masked_text,
};
use async_trait::async_trait;
use object_store::{ObjectStoreExt as _, buffered::BufWriter, path::Path};
use percent_encoding::percent_decode_str;
use reqwest::Url;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
};

use crate::{outgoing::with_causes, storage::ObjectFileStorage};

/// Less than a job may take, so that a slow dump ends cleanly.
const TIMEOUT: Duration = Duration::from_mins(8);
const MAX_REASON_CHARS: usize = 500;
/// The only options of `DATABASE_URL` that `pg_dump` knows too.
const SHARED_OPTIONS: [&str; 4] = ["sslmode", "sslrootcert", "sslcert", "sslkey"];

pub struct PgDumpBackups {
    storage: ObjectFileStorage,
    /// `PG_DUMP`: the program.
    program: String,
    /// Without the password: other programs on the server can read arguments.
    database: String,
    password: Option<String>,
    timeout: Duration,
}

impl PgDumpBackups {
    pub fn new(
        storage: ObjectFileStorage,
        program: &str,
        database_url: &Secret,
    ) -> AppResult<Self> {
        let (database, password) = split_password(database_url.expose())
            .ok_or_else(|| AppError::internal("DATABASE_URL is not a valid address"))?;
        Ok(Self {
            storage,
            program: program.to_owned(),
            database,
            password,
            timeout: TIMEOUT,
        })
    }

    fn start(&self) -> Result<Child, String> {
        let mut command = Command::new(&self.program);
        command
            .args(["--format=custom", "--no-owner", "--no-privileges"])
            .arg("--no-password")
            .arg(format!("--dbname={}", self.database))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(password) = &self.password {
            command.env("PGPASSWORD", password);
        }
        command.spawn().map_err(|error| {
            format!(
                "`{}` could not be started ({error}). Install the PostgreSQL client and set PG_DUMP to its pg_dump.",
                self.program
            )
        })
    }

    /// Copies until `pg_dump` is done. The size, if it went well.
    async fn copy(&self, writer: &mut BufWriter) -> Result<u64, String> {
        let mut child = self.start()?;
        let (Some(mut stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take())
        else {
            return Err("pg_dump has no output.".to_owned());
        };
        let mut complaint = Vec::new();
        // Both at once: a full pipe would stop pg_dump. `stdout` moves in, so
        // pg_dump ends when the storage fails.
        let copied = async move { tokio::io::copy(&mut stdout, writer).await };
        let (copied, _) = tokio::join!(copied, stderr.read_to_end(&mut complaint));
        let size = copied.map_err(|error| with_causes(&error))?;
        let status = child.wait().await.map_err(|error| error.to_string())?;
        if status.success() && size > 0 {
            return Ok(size);
        }
        let complaint = masked_text(&String::from_utf8_lossy(&complaint), MAX_REASON_CHARS);
        Err(complaint.unwrap_or_else(|| format!("pg_dump stopped ({status}).")))
    }
}

/// The address without its password, and the password.
fn split_password(database_url: &str) -> Option<(String, Option<String>)> {
    let mut url = Url::parse(database_url).ok()?;
    let password = url
        .password()
        .map(|encoded| percent_decode_str(encoded).decode_utf8_lossy().into_owned());
    url.set_password(None).ok()?;
    let options: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(name, _)| SHARED_OPTIONS.contains(&name.as_ref()))
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    url.set_query(None);
    if !options.is_empty() {
        url.query_pairs_mut().extend_pairs(options);
    }
    Some((url.to_string(), password))
}

#[async_trait]
impl BackupStore for PgDumpBackups {
    fn is_local(&self) -> bool {
        self.storage.is_local()
    }

    async fn create(&self, key: &str) -> Result<u64, String> {
        let mut writer = BufWriter::new(self.storage.store(), Path::from(key));
        let copied = tokio::time::timeout(self.timeout, self.copy(&mut writer))
            .await
            .unwrap_or_else(|_| {
                let minutes = self.timeout.as_secs() / 60;
                Err(format!(
                    "Stopped: pg_dump took more than {minutes} minutes."
                ))
            });
        let stored = match copied {
            Ok(size) => match writer.shutdown().await {
                Ok(()) => return Ok(size),
                Err(error) => with_causes(&error),
            },
            Err(reason) => reason,
        };
        // Parts that were uploaded already cost money in a bucket.
        if let Err(error) = writer.abort().await {
            tracing::warn!(%error, "the parts of a failed backup were not deleted");
        }
        Err(stored)
    }

    async fn read(&self, key: &str, start: u64, length: u64) -> AppResult<Vec<u8>> {
        let (store, path) = (self.storage.store(), Path::from(key));
        let work = store.get_range(&path, start..start + length);
        let bytes = self.storage.noted(Operation::FileRead, work).await?;
        Ok(bytes.ok_or(AppError::NotFound)?.to_vec())
    }

    async fn delete(&self, key: &str) -> AppResult<()> {
        self.storage.delete(key).await
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, sync::Arc};

    use app_core::config::StorageConfig;

    use super::*;

    const KEY: &str = "backups/2026/12/one.dump";
    const URL: &str =
        "postgres://app:s%40crêt@db:5432/app?sslmode=require&statement-cache-capacity=0";

    /// A folder with a program that plays `pg_dump`.
    fn backups(script: &str) -> (PgDumpBackups, PathBuf) {
        let dir = std::env::temp_dir().join(format!("backup-test-{}", uuid::Uuid::now_v7()));
        let config = StorageConfig::Local {
            dir: dir.display().to_string(),
        };
        let storage = ObjectFileStorage::from_config(&config, &Arc::default()).unwrap();
        let program = dir.join("pg_dump");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let program = program.display().to_string();
        let backups = PgDumpBackups::new(storage, &program, &Secret::new(URL)).unwrap();
        (backups, dir)
    }

    #[test]
    fn the_password_is_taken_out_and_unknown_options_go() {
        let (database, password) = split_password(URL).unwrap();
        assert_eq!(database, "postgres://app@db:5432/app?sslmode=require");
        assert_eq!(password.as_deref(), Some("s@crêt"));
    }

    #[tokio::test]
    async fn the_output_of_pg_dump_is_stored_and_read_in_parts() {
        let (backups, _) = backups("echo \"$PGPASSWORD $*\"");
        let size = backups.create(KEY).await.unwrap();
        let all = backups.read(KEY, 0, size).await.unwrap();
        let text = String::from_utf8(all).unwrap();
        assert_eq!(text.len() as u64, size);
        let (password, arguments) = text.split_once(' ').unwrap();
        assert_eq!(password, "s@crêt");
        assert!(arguments.contains("--format=custom") && !arguments.contains("s@cr"));
        let part = backups.read(KEY, 0, 4).await.unwrap();
        assert_eq!(part, &text.as_bytes()[..4]);
        backups.delete(KEY).await.unwrap();
        assert!(backups.read(KEY, 0, 4).await.is_err());
    }

    #[tokio::test]
    async fn a_failed_dump_leaves_nothing_and_says_why() {
        let (backups, dir) = backups("echo half; echo 'server version mismatch' >&2; exit 1");
        let reason = backups.create(KEY).await.unwrap_err();
        assert!(reason.contains("version mismatch"), "{reason}");
        assert!(!dir.join(KEY).exists());
    }

    #[tokio::test]
    async fn a_slow_dump_is_stopped() {
        let (backups, dir) = backups("echo half; exec sleep 30");
        let backups = PgDumpBackups {
            timeout: Duration::from_millis(200),
            ..backups
        };
        let reason = backups.create(KEY).await.unwrap_err();
        assert!(reason.contains("Stopped"), "{reason}");
        assert!(!dir.join(KEY).exists());
    }

    #[tokio::test]
    async fn a_missing_program_is_explained() {
        let (backups, _) = backups("");
        let backups = PgDumpBackups {
            program: "/nowhere/pg_dump".into(),
            ..backups
        };
        let reason = backups.create(KEY).await.unwrap_err();
        assert!(reason.contains("PG_DUMP"), "{reason}");
    }
}
