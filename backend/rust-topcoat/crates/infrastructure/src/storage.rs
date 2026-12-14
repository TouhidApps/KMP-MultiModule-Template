//! [`FileStorage`] over `object_store`: a local folder or any S3-compatible
//! bucket (AWS S3, `MinIO`, Cloudflare R2, `DigitalOcean` Spaces, Backblaze B2).

use std::sync::Arc;

use app_core::{
    config::StorageConfig,
    error::{AppError, AppResult},
};
use app_domain::files::FileStorage;
use async_trait::async_trait;
use object_store::{
    ObjectStore, ObjectStoreExt as _, PutPayload, aws::AmazonS3Builder, local::LocalFileSystem,
    path::Path,
};

#[derive(Debug, Clone)]
pub struct ObjectFileStorage {
    store: Arc<dyn ObjectStore>,
}

impl ObjectFileStorage {
    /// Builds the store from configuration. A local folder is created when
    /// missing.
    pub fn from_config(config: &StorageConfig) -> AppResult<Self> {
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
        Ok(Self { store })
    }
}

fn internal(error: impl std::fmt::Display) -> AppError {
    AppError::Internal(format!("file storage: {error}"))
}

#[async_trait]
impl FileStorage for ObjectFileStorage {
    async fn put(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> AppResult<()> {
        self.store
            .put(&Path::from(key), PutPayload::from(bytes))
            .await
            .map(|_| ())
            .map_err(internal)
    }

    async fn get(&self, key: &str) -> AppResult<Option<Vec<u8>>> {
        match self.store.get(&Path::from(key)).await {
            Ok(result) => Ok(Some(result.bytes().await.map_err(internal)?.to_vec())),
            Err(object_store::Error::NotFound { .. }) => Ok(None),
            Err(error) => Err(internal(error)),
        }
    }

    async fn delete(&self, key: &str) -> AppResult<()> {
        match self.store.delete(&Path::from(key)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(error) => Err(internal(error)),
        }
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
        let storage = ObjectFileStorage::from_config(&StorageConfig::Local {
            dir: dir.display().to_string(),
        })
        .unwrap();

        round_trip(&storage).await;
        assert!(dir.is_dir(), "the folder is created");
    }

    /// Run with `docker compose --profile s3 up -d s3 s3-setup`.
    #[tokio::test]
    #[ignore = "needs S3 (docker compose --profile s3)"]
    async fn an_s3_bucket_stores_reads_and_deletes() {
        let storage = ObjectFileStorage::from_config(&StorageConfig::S3 {
            endpoint: Some(
                std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://localhost:8333".into()),
            ),
            bucket: "app-files".into(),
            region: "us-east-1".into(),
            access_key_id: "dev-access-key".into(),
            secret_access_key: Secret::new("dev-secret-key"),
        })
        .unwrap();

        round_trip(&storage).await;
    }
}
