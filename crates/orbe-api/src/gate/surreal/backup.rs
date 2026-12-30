//! SurrealDB-backed `BackupStore` (P4).
//!
//! Uses SurrealDB's native export/import (`.surql` dump) through a temporary
//! file. Import is validated against a throwaway in-memory probe first and the
//! live tables are cleared before restoring, so a corrupt dump never wipes the
//! current data.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use surrealdb::engine::local::{Db, Mem};
use surrealdb::Surreal;

use super::super::ports::{BackupStore, RepoError};

const TABLES: &[&str] = &[
    "product",
    "category",
    "supplier",
    "stock_movement",
    "product_image",
    "receipt",
    "audit",
    "task",
    "package",
    "decision",
    "lease",
];

#[derive(Clone)]
pub struct SurrealBackupStore {
    db: Arc<Surreal<Db>>,
}

impl SurrealBackupStore {
    pub fn new(db: Arc<Surreal<Db>>) -> Self {
        Self { db }
    }
}

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_path(kind: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("orbe-{kind}-{}-{n}.surql", std::process::id()))
}

fn map_db_err(e: surrealdb::Error) -> RepoError {
    RepoError::Backend(e.to_string())
}

fn validate_dump(bytes: &[u8]) -> Result<&str, RepoError> {
    if bytes.is_empty() {
        return Err(RepoError::Backend("empty backup payload".into()));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| RepoError::Backend("backup is not UTF-8 SurrealQL".into()))?;
    if text.trim().is_empty() {
        return Err(RepoError::Backend("empty backup payload".into()));
    }
    Ok(text)
}

async fn probe_import(bytes: &[u8]) -> Result<(), RepoError> {
    let path = temp_path("probe");
    if let Err(e) = tokio::fs::write(&path, bytes).await {
        return Err(RepoError::Backend(format!("probe write: {e}")));
    }
    let res = async {
        let probe = Surreal::new::<Mem>(()).await.map_err(map_db_err)?;
        probe
            .use_ns("orbe")
            .use_db("inventory")
            .await
            .map_err(map_db_err)?;
        probe.import(&path).await.map_err(map_db_err)?;
        Ok::<(), RepoError>(())
    }
    .await;
    let _ = tokio::fs::remove_file(&path).await;
    res
}

#[async_trait]
impl BackupStore for SurrealBackupStore {
    fn backend(&self) -> &'static str {
        "surreal-mem"
    }

    async fn export(&self) -> Result<Vec<u8>, RepoError> {
        let path = temp_path("export");
        let export = self.db.export(&path).await;
        let res = match export {
            Ok(()) => tokio::fs::read(&path)
                .await
                .map_err(|e| RepoError::Backend(format!("backup read: {e}"))),
            Err(e) => Err(map_db_err(e)),
        };
        let _ = tokio::fs::remove_file(&path).await;
        res
    }

    async fn import(&self, bytes: &[u8]) -> Result<(), RepoError> {
        validate_dump(bytes)?;
        probe_import(bytes).await?;

        let clear = TABLES
            .iter()
            .map(|t| format!("DELETE {t};"))
            .collect::<Vec<_>>()
            .join(" ");
        let response = self.db.query(clear).await.map_err(map_db_err)?;
        response
            .check()
            .map_err(|e| RepoError::Backend(format!("clear tables: {e}")))?;

        let path = temp_path("import");
        if let Err(e) = tokio::fs::write(&path, bytes).await {
            return Err(RepoError::Backend(format!("import write: {e}")));
        }
        let res = self.db.import(&path).await.map_err(map_db_err);
        let _ = tokio::fs::remove_file(&path).await;
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::NewProduct;
    use crate::gate::ports::ProductRepo;
    use crate::gate::surreal::{open, SurrealMovementLog, SurrealProductRepo};

    async fn repo(db: &Arc<Surreal<Db>>) -> SurrealProductRepo {
        SurrealProductRepo::new(db.clone(), Arc::new(SurrealMovementLog::new(db.clone())))
    }

    #[tokio::test]
    async fn export_restore_replaces_state_and_validates() {
        let db = open().await.unwrap();
        let products = repo(&db).await;
        let backup = SurrealBackupStore::new(db.clone());

        products
            .create(NewProduct {
                sku: "B1".into(),
                name: "Before".into(),
                price_cents: 100,
                stock: 5,
                min_stock: 1,
                category: None,
                supplier: None,
            })
            .await
            .unwrap();
        let dump = backup.export().await.unwrap();
        let text = String::from_utf8(dump.clone()).unwrap();
        assert!(text.contains("B1"), "dump should contain product B1");

        // mutate after the snapshot: add B2 and delete B1
        products
            .create(NewProduct {
                sku: "B2".into(),
                name: "After".into(),
                price_cents: 200,
                stock: 7,
                min_stock: 1,
                category: None,
                supplier: None,
            })
            .await
            .unwrap();
        products.delete("B1").await.unwrap();

        backup.import(&dump).await.unwrap();
        let all = products.list().await.unwrap();
        let skus: Vec<&str> = all.iter().map(|p| p.sku.as_str()).collect();
        assert_eq!(skus, vec!["B1"], "restore must replace, not merge");

        // corrupt/empty payloads are rejected without touching the live store
        assert!(backup.import(b"").await.is_err());
        assert!(backup.import(b"NOT VALID SURREALQL ???").await.is_err());
        assert_eq!(products.list().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn rejects_non_utf8_payload() {
        let db = open().await.unwrap();
        let backup = SurrealBackupStore::new(db);
        assert!(backup.import(&[0xff, 0xfe, 0xfd]).await.is_err());
    }
}
