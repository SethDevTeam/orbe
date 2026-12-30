//! Operational backup/restore use cases (P4).
//!
//! Flow owns the portable envelope (format + version + base64 payload) and
//! validation; the concrete dump format stays behind the `BackupStore` port so
//! another backend (cloud object store, managed DB snapshot) can implement the
//! same contract later.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::flow::FlowError;
use crate::gate::BackupStore;

pub const BACKUP_FORMAT: &str = "orbe-backup";
pub const BACKUP_VERSION: u32 = 1;

/// Portable backup document exchanged over REST/CLI.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BackupEnvelope {
    pub format: String,
    pub version: u32,
    pub created_at: DateTime<Utc>,
    pub backend: String,
    /// Base64 of the backend dump; opaque to flow, validated by the adapter.
    pub data: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestoreReport {
    pub format: String,
    pub version: u32,
    pub bytes: usize,
}

pub async fn export_backup(store: &dyn BackupStore) -> Result<BackupEnvelope, FlowError> {
    let bytes = store.export().await?;
    Ok(BackupEnvelope {
        format: BACKUP_FORMAT.to_string(),
        version: BACKUP_VERSION,
        created_at: Utc::now(),
        backend: store.backend().to_string(),
        data: B64.encode(bytes),
    })
}

pub async fn restore_backup(
    store: &dyn BackupStore,
    envelope: &BackupEnvelope,
) -> Result<RestoreReport, FlowError> {
    let invalid = |reason: String| FlowError::Invalid {
        field: "backup",
        reason,
    };
    if envelope.format != BACKUP_FORMAT {
        return Err(invalid(format!("unsupported format `{}`", envelope.format)));
    }
    if envelope.version != BACKUP_VERSION {
        return Err(invalid(format!("unsupported version {}", envelope.version)));
    }
    if !envelope.backend.is_empty() && envelope.backend != store.backend() {
        return Err(invalid(format!(
            "backup backend `{}` does not match store `{}`",
            envelope.backend,
            store.backend()
        )));
    }
    let bytes = B64
        .decode(envelope.data.as_bytes())
        .map_err(|e| invalid(format!("invalid base64 payload: {e}")))?;
    if bytes.is_empty() {
        return Err(invalid("empty backup payload".into()));
    }
    store.import(&bytes).await?;
    Ok(RestoreReport {
        format: envelope.format.clone(),
        version: envelope.version,
        bytes: bytes.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::RepoError;
    use async_trait::async_trait;
    use std::sync::Mutex;

    struct FakeStore {
        backend: &'static str,
        data: Mutex<Vec<u8>>,
        imports: Mutex<usize>,
    }

    #[async_trait]
    impl BackupStore for FakeStore {
        fn backend(&self) -> &'static str {
            self.backend
        }
        async fn export(&self) -> Result<Vec<u8>, RepoError> {
            Ok(b"DUMP:product:A001".to_vec())
        }
        async fn import(&self, bytes: &[u8]) -> Result<(), RepoError> {
            if bytes == b"bad" {
                return Err(RepoError::Backend("corrupt dump".into()));
            }
            *self.data.lock().unwrap() = bytes.to_vec();
            *self.imports.lock().unwrap() += 1;
            Ok(())
        }
    }

    fn store() -> FakeStore {
        FakeStore {
            backend: "fake",
            data: Mutex::new(Vec::new()),
            imports: Mutex::new(0),
        }
    }

    #[tokio::test]
    async fn round_trip_envelope_and_restore() {
        let s = store();
        let env = export_backup(&s).await.unwrap();
        assert_eq!(env.format, BACKUP_FORMAT);
        assert_eq!(env.version, BACKUP_VERSION);
        assert_eq!(env.backend, "fake");
        assert_eq!(
            B64.decode(env.data.as_bytes()).unwrap(),
            b"DUMP:product:A001"
        );

        let report = restore_backup(&s, &env).await.unwrap();
        assert_eq!(report.bytes, b"DUMP:product:A001".len());
        assert_eq!(*s.data.lock().unwrap(), b"DUMP:product:A001");
        assert_eq!(*s.imports.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn rejects_bad_format_version_backend_and_payload() {
        let s = store();
        let mut env = export_backup(&s).await.unwrap();

        env.format = "other".into();
        assert!(matches!(
            restore_backup(&s, &env).await,
            Err(FlowError::Invalid { .. })
        ));

        let mut env = export_backup(&s).await.unwrap();
        env.version = 99;
        assert!(matches!(
            restore_backup(&s, &env).await,
            Err(FlowError::Invalid { .. })
        ));

        let mut env = export_backup(&s).await.unwrap();
        env.backend = "surreal-mem".into();
        assert!(matches!(
            restore_backup(&s, &env).await,
            Err(FlowError::Invalid { .. })
        ));

        let mut env = export_backup(&s).await.unwrap();
        env.data = "!!!not-base64".into();
        assert!(matches!(
            restore_backup(&s, &env).await,
            Err(FlowError::Invalid { .. })
        ));

        let mut env = export_backup(&s).await.unwrap();
        env.data = String::new();
        assert!(matches!(
            restore_backup(&s, &env).await,
            Err(FlowError::Invalid { .. })
        ));
        assert_eq!(*s.imports.lock().unwrap(), 0);
    }
}
