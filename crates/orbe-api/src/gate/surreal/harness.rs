//! SurrealDB-backed `HarnessStore` (receipts, audit trail, tasks, leases).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use surrealdb::engine::local::Db;
use surrealdb::types::{RecordId, SurrealValue};
use surrealdb::Surreal;

use super::super::ports::{HarnessStore, RepoError};
use crate::core::{AuditEntry, DecisionMemoryEntry, DecisionPackage, Lease, Receipt, Task};

/// Minimal row for tables whose JSON lives in a single `data` column.
#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct PayloadRow {
    data: String,
}

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct ReceiptRow {
    id: RecordId,
    idem_key: String,
    data: String,
}

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct AuditRow {
    entry: String,
}

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct TaskRow {
    id: RecordId,
    data: String,
}

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct LeaseRow {
    resource: String,
    holder: String,
    #[serde(default)]
    task_id: Option<String>,
    expires_ms: i64,
}

impl LeaseRow {
    fn into_core(self) -> Lease {
        Lease {
            resource: self.resource,
            holder: self.holder,
            task_id: self.task_id,
            expires_at: ms_to_utc(self.expires_ms),
        }
    }
}

fn ms_to_utc(ms: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Utc::now)
}

fn parse_json<T: DeserializeOwned>(s: &str) -> Result<T, RepoError> {
    serde_json::from_str(s).map_err(|e| RepoError::Backend(format!("harness json: {e}")))
}

fn to_json<T: Serialize>(v: &T) -> Result<String, RepoError> {
    serde_json::to_string(v).map_err(|e| RepoError::Backend(format!("harness json: {e}")))
}

#[derive(Clone)]
pub struct SurrealHarnessStore {
    db: Arc<Surreal<Db>>,
    /// Serialises the read-check-write of `acquire_lease` inside this process.
    lease_lock: Arc<tokio::sync::Mutex<()>>,
}

impl SurrealHarnessStore {
    pub fn new(db: Arc<Surreal<Db>>) -> Self {
        Self {
            db,
            lease_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    async fn save_payload(&self, table: &str, id: &str, data: &str) -> Result<(), RepoError> {
        let sql = format!("SELECT * FROM type::record('{table}', $id)");
        let existing: Option<PayloadRow> = self
            .db
            .query(&sql)
            .bind(("id", id.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        let stmt = if existing.is_some() {
            format!("UPDATE type::record('{table}', $id) SET data = $data")
        } else {
            format!("CREATE type::record('{table}', $id) SET data = $data")
        };
        self.db
            .query(stmt)
            .bind(("id", id.to_string()))
            .bind(("data", data.to_string()))
            .await
            .map_err(map_db_err)?;
        Ok(())
    }

    async fn get_payload(&self, table: &str, id: &str) -> Result<Option<String>, RepoError> {
        let sql = format!("SELECT * FROM type::record('{table}', $id)");
        let row: Option<PayloadRow> = self
            .db
            .query(sql)
            .bind(("id", id.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(row.map(|r| r.data))
    }
}

#[async_trait]
impl HarnessStore for SurrealHarnessStore {
    async fn receipt_by_key(&self, key: &str) -> Result<Option<Receipt>, RepoError> {
        let mut res = self
            .db
            .query("SELECT * FROM receipt WHERE idem_key = $key LIMIT 1")
            .bind(("key", key.to_string()))
            .await
            .map_err(map_db_err)?;
        let row: Option<ReceiptRow> = res.take(0).map_err(map_db_err)?;
        row.map(|r| parse_json(&r.data)).transpose()
    }

    async fn receipt_by_id(&self, id: &str) -> Result<Option<Receipt>, RepoError> {
        let row: Option<ReceiptRow> = self
            .db
            .query("SELECT * FROM type::record('receipt', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        row.map(|r| parse_json(&r.data)).transpose()
    }

    async fn save_receipt(&self, receipt: &Receipt) -> Result<(), RepoError> {
        let data = to_json(receipt)?;
        let existing: Option<ReceiptRow> = self
            .db
            .query("SELECT * FROM type::record('receipt', $id)")
            .bind(("id", receipt.id.clone()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        let stmt = if existing.is_some() {
            "UPDATE type::record('receipt', $id) SET idem_key = $key, data = $data"
        } else {
            "CREATE type::record('receipt', $id) SET idem_key = $key, data = $data"
        };
        self.db
            .query(stmt)
            .bind(("id", receipt.id.clone()))
            .bind(("key", receipt.idempotency_key.clone()))
            .bind(("data", data))
            .await
            .map_err(map_db_err)?;
        Ok(())
    }

    async fn append_audit(&self, entry: &AuditEntry) -> Result<(), RepoError> {
        let data = to_json(entry)?;
        self.db
            .query("CREATE audit SET entry = $entry")
            .bind(("entry", data))
            .await
            .map_err(map_db_err)?;
        Ok(())
    }

    async fn list_audits(&self) -> Result<Vec<AuditEntry>, RepoError> {
        let rows: Vec<AuditRow> = self
            .db
            .query("SELECT * FROM audit ORDER BY at ASC")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        rows.iter().map(|r| parse_json(&r.entry)).collect()
    }

    async fn save_task(&self, task: &Task) -> Result<(), RepoError> {
        let data = to_json(task)?;
        self.save_payload("task", &task.id, &data).await
    }

    async fn list_tasks(&self) -> Result<Vec<Task>, RepoError> {
        let rows: Vec<TaskRow> = self
            .db
            .query("SELECT * FROM task ORDER BY at ASC")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        rows.iter().map(|r| parse_json(&r.data)).collect()
    }

    async fn get_task(&self, id: &str) -> Result<Task, RepoError> {
        match self.get_payload("task", id).await? {
            Some(data) => parse_json(&data),
            None => Err(RepoError::NotFound(format!("task:{id}"))),
        }
    }

    async fn save_package(&self, pkg: &DecisionPackage) -> Result<(), RepoError> {
        let data = to_json(pkg)?;
        self.save_payload("package", &pkg.id, &data).await
    }

    async fn get_package(&self, id: &str) -> Result<Option<DecisionPackage>, RepoError> {
        match self.get_payload("package", id).await? {
            Some(data) => parse_json(&data).map(Some),
            None => Ok(None),
        }
    }

    async fn list_packages(&self) -> Result<Vec<DecisionPackage>, RepoError> {
        let rows: Vec<PayloadRow> = self
            .db
            .query("SELECT * FROM package ORDER BY at ASC")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        rows.iter().map(|r| parse_json(&r.data)).collect()
    }

    async fn append_decision(&self, entry: &DecisionMemoryEntry) -> Result<(), RepoError> {
        let data = to_json(entry)?;
        self.db
            .query("CREATE decision SET data = $data")
            .bind(("data", data))
            .await
            .map_err(map_db_err)?;
        Ok(())
    }

    async fn list_decisions(&self) -> Result<Vec<DecisionMemoryEntry>, RepoError> {
        let rows: Vec<PayloadRow> = self
            .db
            .query("SELECT * FROM decision ORDER BY at ASC")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        rows.iter().map(|r| parse_json(&r.data)).collect()
    }

    async fn acquire_lease(
        &self,
        resource: &str,
        holder: &str,
        task_id: Option<&str>,
        now: DateTime<Utc>,
        ttl_secs: i64,
    ) -> Result<Option<Lease>, RepoError> {
        let _guard = self.lease_lock.lock().await;
        let now_ms = now.timestamp_millis();
        let expires_ms = now_ms + ttl_secs * 1000;

        let existing: Option<LeaseRow> = self
            .db
            .query("SELECT * FROM lease WHERE resource = $resource LIMIT 1")
            .bind(("resource", resource.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;

        if let Some(row) = &existing {
            if row.expires_ms > now_ms && row.holder != holder {
                return Ok(None);
            }
        }

        if existing.is_some() {
            self.db
                .query(
                    "UPDATE lease SET holder = $holder, task_id = $task_id, \
                     expires_ms = $expires_ms WHERE resource = $resource",
                )
                .bind(("resource", resource.to_string()))
                .bind(("holder", holder.to_string()))
                .bind(("task_id", task_id.map(String::from)))
                .bind(("expires_ms", expires_ms))
                .await
                .map_err(map_db_err)?;
        } else {
            self.db
                .query(
                    "CREATE lease SET resource = $resource, holder = $holder, \
                     task_id = $task_id, expires_ms = $expires_ms",
                )
                .bind(("resource", resource.to_string()))
                .bind(("holder", holder.to_string()))
                .bind(("task_id", task_id.map(String::from)))
                .bind(("expires_ms", expires_ms))
                .await
                .map_err(map_db_err)?;
        }

        Ok(Some(Lease {
            resource: resource.to_string(),
            holder: holder.to_string(),
            task_id: task_id.map(String::from),
            expires_at: ms_to_utc(expires_ms),
        }))
    }

    async fn release_lease(&self, resource: &str, holder: &str) -> Result<(), RepoError> {
        self.db
            .query("DELETE lease WHERE resource = $resource AND holder = $holder")
            .bind(("resource", resource.to_string()))
            .bind(("holder", holder.to_string()))
            .await
            .map_err(map_db_err)?;
        Ok(())
    }

    async fn get_lease(&self, resource: &str) -> Result<Option<Lease>, RepoError> {
        let row: Option<LeaseRow> = self
            .db
            .query("SELECT * FROM lease WHERE resource = $resource LIMIT 1")
            .bind(("resource", resource.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(row.map(LeaseRow::into_core))
    }
}

fn map_db_err(e: surrealdb::Error) -> RepoError {
    let msg = e.to_string();
    if msg.contains("already exists") || msg.to_lowercase().contains("unique") {
        RepoError::UniqueViolation(msg)
    } else {
        RepoError::Backend(msg)
    }
}
