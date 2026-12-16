//! [`FileStorage`] over `object_store`: a local folder or any S3-compatible
//! bucket (AWS S3, `MinIO`, Cloudflare R2, `DigitalOcean` Spaces, Backblaze B2).

use std::sync::Arc;

use app_core::{
    config::StorageConfig,
    error::{AppError, AppResult},
};
use app_domain::{
    files::FileStorage,
    outgoing_calls::{CallRecorder, Operation},
    shared::{ServiceCheck, ServiceState},
};
use async_trait::async_trait;
use object_store::{
    ObjectStore, ObjectStoreExt as _, PutPayload, aws::AmazonS3Builder, local::LocalFileSystem,
    path::Path,
};

use crate::outgoing::{Call, with_causes};

#[derive(Debug, Clone)]
pub struct ObjectFileStorage {
    store: Arc<dyn ObjectStore>,
    /// `None` for a local folder: that calls nobody.
    calls: Option<Arc<CallRecorder>>,
}

impl ObjectFileStorage {
    /// Builds the store from configuration. A local folder is created when
    /// missing.
    pub fn from_config(config: &StorageConfig, calls: &Arc<CallRecorder>) -> AppResult<Self> {
        let store: Arc<dyn ObjectStore> = match config {
            StorageConfig::Local { dir } => {
                std::fs::create_dir_all(dir).map_err(|error| {
                    AppError::Internal(format!("cannot create FILES_DIR `{dir}`: {error}"))
                })?;
                Arc::new(LocalFileSystem::new_with_prefix(dir).map_err(internal)?)
            }
            StorageConfig::S3 {
                endpoint,
                bucket,
                region,
                access_key_id,
                secret_access_key,
            } => {
                let mut builder = AmazonS3Builder::new()
                    .with_bucket_name(bucket)
                    .with_region(region)
                    .with_access_key_id(access_key_id)
                    .with_secret_access_key(secret_access_key.expose());
                if let Some(endpoint) = endpoint {
                    // MinIO and most S3-compatible services use path-style
                    // URLs; plain http is allowed for a local MinIO only.
                    builder = builder
                        .with_endpoint(endpoint)
                        .with_virtual_hosted_style_request(false)
                        .with_allow_http(endpoint.starts_with("http://"));
                }
                Arc::new(builder.build().map_err(internal)?)
            }
        };
        let calls = matches!(config, StorageConfig::S3 { .. }).then(|| calls.clone());
        Ok(Self { store, calls })
    }

    #[must_use]
    pub fn is_local(&self) -> bool {
        self.calls.is_none()
    }

    pub(crate) fn store(&self) -> Arc<dyn ObjectStore> {
        self.store.clone()
    }

    /// Runs one call to the bucket and notes it. A missing file is an answer,
    /// not a failure.
    pub(crate) async fn noted<T>(
        &self,
        operation: Operation,
        work: impl Future<Output = object_store::Result<T>>,
    ) -> AppResult<Option<T>> {
        let call = self
            .calls
            .as_ref()
            .map(|calls| Call::start(calls, operation));
        let result = match work.await {
            Ok(value) => Ok(Some(value)),
            Err(object_store::Error::NotFound { .. }) => Ok(None),
            Err(error) => Err(with_causes(&error)),
        };
        if let Some(call) = call {
            call.finish(None, result.as_ref().err().cloned());
        }
        result.map_err(internal)
    }
}

/// The folder of the small files the check writes. Not under `public/`.
const CHECK_FOLDER: &str = "health-check";

#[async_trait]
impl ServiceCheck for ObjectFileStorage {
    /// Writes, reads and deletes a small file: only that finds a full disk or
    /// a key that may read but not write.
    async fn check(&self) -> ServiceState {
        let key = format!("{CHECK_FOLDER}/{}", uuid::Uuid::now_v7());
        let content = b"ok".to_vec();
        let tried = async {
            self.put(&key, content.clone(), "text/plain").await?;
            let read = self.get(&key).await?;
            self.delete(&key).await?;
            AppResult::Ok(read)
        };
        let place = if self.is_local() {
            "The folder on this server"
        } else {
            "The S3 bucket"
        };
        match tried.await {
            Ok(Some(read)) if read == content => {
                ServiceState::Working(format!("{place} stores, reads and deletes files."))
            }
            Ok(_) => ServiceState::Failed(format!("{place} did not return a file just stored.")),
            Err(AppError::Internal(reason)) => ServiceState::Failed(reason),
            Err(error) => ServiceState::Failed(error.to_string()),
        }
    }
}

fn internal(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("file storage: {error}"))
}

#[async_trait]
impl FileStorage for ObjectFileStorage {
    async fn put(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> AppResult<()> {
        let path = Path::from(key);
        let work = self.store.put(&path, PutPayload::from(bytes));
        match self.noted(Operation::FileWrite, work).await? {
            Some(_) => Ok(()),
            None => Err(internal("the bucket or folder is missing")),
        }
    }

    async fn get(&self, key: &str) -> AppResult<Option<Vec<u8>>> {
        let path = Path::from(key);
        let work = async { self.store.get(&path).await?.bytes().await };
        let bytes = self.noted(Operation::FileRead, work).await?;
        Ok(bytes.map(|bytes| bytes.to_vec()))
    }

    async fn delete(&self, key: &str) -> AppResult<()> {
        let path = Path::from(key);
        let work = self.store.delete(&path);
        self.noted(Operation::FileDelete, work).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use app_core::config::{Secret, StorageConfig};

    use super::*;

    async fn round_trip(storage: &ObjectFileStorage) {
        let key = format!("public/2026/12/{}.png", uuid::Uuid::now_v7());

        assert_eq!(storage.get(&key).await.unwrap(), None);
        storage
            .put(&key, b"bytes".to_vec(), "image/png")
            .await
            .unwrap();
        assert_eq!(storage.get(&key).await.unwrap(), Some(b"bytes".to_vec()));
        storage.delete(&key).await.unwrap();
        storage.delete(&key).await.unwrap();
        assert_eq!(storage.get(&key).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_local_folder_stores_reads_and_deletes() {
        let dir = std::env::temp_dir().join(format!("files-test-{}", uuid::Uuid::now_v7()));
        let calls = Arc::new(CallRecorder::default());
        let storage = ObjectFileStorage::from_config(
            &StorageConfig::Local {
                dir: dir.display().to_string(),
            },
            &calls,
        )
        .unwrap();

        round_trip(&storage).await;
        assert!(dir.is_dir(), "the folder is created");
        assert!(matches!(storage.check().await, ServiceState::Working(_)));
        let left = std::fs::read_dir(dir.join(CHECK_FOLDER)).map_or(0, Iterator::count);
        assert_eq!(left, 0, "the check cleans up");
        assert!(calls.take().is_empty(), "a folder is not another service");
    }

    /// Run with `docker compose --profile s3 up -d s3 s3-setup`.
    #[tokio::test]
    #[ignore = "needs S3 (docker compose --profile s3)"]
    async fn an_s3_bucket_stores_reads_and_deletes() {
        let calls = Arc::new(CallRecorder::default());
        let storage = ObjectFileStorage::from_config(
            &StorageConfig::S3 {
                endpoint: Some(
                    std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://localhost:8333".into()),
                ),
                bucket: "app-files".into(),
                region: "us-east-1".into(),
                access_key_id: "dev-access-key".into(),
                secret_access_key: Secret::new("dev-secret-key"),
            },
            &calls,
        )
        .unwrap();

        round_trip(&storage).await;
        let noted = calls.take();
        let tallies: Vec<_> = noted
            .tallies
            .iter()
            .map(|((_, operation), tally)| (*operation, tally.calls, tally.failures))
            .collect();
        assert_eq!(
            tallies,
            [
                (Operation::FileWrite, 1, 0),
                (Operation::FileRead, 3, 0),
                (Operation::FileDelete, 2, 0)
            ]
        );
        assert!(matches!(storage.check().await, ServiceState::Working(_)));
    }
}
