//! In-memory harness adapters.
//!
//! Used by flow tests and as the default task tracker when the `br` mirror is
//! not enabled (`ORBE_TASK_QUEUE=br` opts into `gate::tracker::BrTaskTracker`).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::ports::{HarnessStore, RepoError, TaskTracker};
use crate::core::{
    AuditEntry, DecisionMemoryEntry, DecisionPackage, Lease, Receipt, Task, TaskState,
};

#[derive(Default)]
pub struct MemoryHarnessStore {
    receipts: Mutex<Vec<Receipt>>,
    audits: Mutex<Vec<AuditEntry>>,
    tasks: Mutex<Vec<Task>>,
    leases: Mutex<Vec<Lease>>,
    packages: Mutex<Vec<DecisionPackage>>,
    decisions: Mutex<Vec<DecisionMemoryEntry>>,
}

#[async_trait]
impl HarnessStore for MemoryHarnessStore {
    async fn receipt_by_key(&self, key: &str) -> Result<Option<Receipt>, RepoError> {
        Ok(self
            .receipts
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.idempotency_key == key)
            .cloned())
    }

    async fn receipt_by_id(&self, id: &str) -> Result<Option<Receipt>, RepoError> {
        Ok(self
            .receipts
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.id == id)
            .cloned())
    }

    async fn save_receipt(&self, receipt: &Receipt) -> Result<(), RepoError> {
        let mut list = self.receipts.lock().unwrap();
        match list.iter_mut().find(|r| r.id == receipt.id) {
            Some(existing) => *existing = receipt.clone(),
            None => list.push(receipt.clone()),
        }
        Ok(())
    }

    async fn append_audit(&self, entry: &AuditEntry) -> Result<(), RepoError> {
        self.audits.lock().unwrap().push(entry.clone());
        Ok(())
    }

    async fn list_audits(&self) -> Result<Vec<AuditEntry>, RepoError> {
        Ok(self.audits.lock().unwrap().clone())
    }

    async fn save_task(&self, task: &Task) -> Result<(), RepoError> {
        let mut list = self.tasks.lock().unwrap();
        match list.iter_mut().find(|t| t.id == task.id) {
            Some(existing) => *existing = task.clone(),
            None => list.push(task.clone()),
        }
        Ok(())
    }

    async fn list_tasks(&self) -> Result<Vec<Task>, RepoError> {
        Ok(self.tasks.lock().unwrap().clone())
    }

    async fn get_task(&self, id: &str) -> Result<Task, RepoError> {
        self.tasks
            .lock()
            .unwrap()
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .ok_or_else(|| RepoError::NotFound(format!("task:{id}")))
    }

    async fn save_package(&self, pkg: &DecisionPackage) -> Result<(), RepoError> {
        let mut list = self.packages.lock().unwrap();
        match list.iter_mut().find(|p| p.id == pkg.id) {
            Some(existing) => *existing = pkg.clone(),
            None => list.push(pkg.clone()),
        }
        Ok(())
    }

    async fn get_package(&self, id: &str) -> Result<Option<DecisionPackage>, RepoError> {
        Ok(self
            .packages
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.id == id)
            .cloned())
    }

    async fn list_packages(&self) -> Result<Vec<DecisionPackage>, RepoError> {
        Ok(self.packages.lock().unwrap().clone())
    }

    async fn append_decision(&self, entry: &DecisionMemoryEntry) -> Result<(), RepoError> {
        self.decisions.lock().unwrap().push(entry.clone());
        Ok(())
    }

    async fn list_decisions(&self) -> Result<Vec<DecisionMemoryEntry>, RepoError> {
        Ok(self.decisions.lock().unwrap().clone())
    }

    async fn acquire_lease(
        &self,
        resource: &str,
        holder: &str,
        task_id: Option<&str>,
        now: DateTime<Utc>,
        ttl_secs: i64,
    ) -> Result<Option<Lease>, RepoError> {
        let mut leases = self.leases.lock().unwrap();
        let existing = leases.iter().find(|l| l.resource == resource);
        if let Some(l) = existing {
            if l.is_active(now) && l.holder != holder {
                return Ok(None);
            }
        }
        leases.retain(|l| l.resource != resource);
        let lease = Lease {
            resource: resource.to_string(),
            holder: holder.to_string(),
            task_id: task_id.map(String::from),
            expires_at: now + chrono::Duration::seconds(ttl_secs),
        };
        leases.push(lease.clone());
        Ok(Some(lease))
    }

    async fn release_lease(&self, resource: &str, holder: &str) -> Result<(), RepoError> {
        self.leases
            .lock()
            .unwrap()
            .retain(|l| !(l.resource == resource && l.holder == holder));
        Ok(())
    }

    async fn get_lease(&self, resource: &str) -> Result<Option<Lease>, RepoError> {
        Ok(self
            .leases
            .lock()
            .unwrap()
            .iter()
            .find(|l| l.resource == resource)
            .cloned())
    }
}

/// Local tracker used when the `br` mirror is disabled (default).
#[derive(Default)]
pub struct MemoryTaskTracker {
    next: AtomicU32,
    updates: Mutex<Vec<(String, TaskState)>>,
}

impl MemoryTaskTracker {
    pub fn updates(&self) -> Vec<(String, TaskState)> {
        self.updates.lock().unwrap().clone()
    }
}

#[async_trait]
impl TaskTracker for MemoryTaskTracker {
    async fn track(&self, _title: &str) -> Result<String, RepoError> {
        let n = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        Ok(format!("mem-{n}"))
    }

    async fn update(&self, external_id: &str, state: TaskState) -> Result<(), RepoError> {
        self.updates
            .lock()
            .unwrap()
            .push((external_id.to_string(), state));
        Ok(())
    }
}
