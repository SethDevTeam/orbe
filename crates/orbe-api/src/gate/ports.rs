//! Gate · Ports (hexagonal traits).
//!
//! Flow use cases depend on these traits, not on SurrealDB. The `surreal`
//! submodule provides the concrete adapter.
//!
//! V1 invariant: Wire (REST) and Dioxus UI never reach into gate directly
//! for entity storage — they call flow use cases that hold a `&dyn ProductRepo`.

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::core::{
    AuditEntry, Category, DecisionError, DecisionMemoryEntry, DecisionPackage, DecisionRequest,
    DecisionResponse, Lease, MovementKind, NewCategory, NewMovement, NewProduct, NewSupplier,
    Product, Receipt, StockMovement, Supplier, Task, TaskState,
};

/// Domain error from a port call. Surreal-specific errors map to one of these.
#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("unique constraint violated: {0}")]
    UniqueViolation(String),
    #[error("backend error: {0}")]
    Backend(String),
}

/// Persistence port for products.
#[async_trait]
pub trait ProductRepo: Send + Sync {
    async fn create(&self, p: NewProduct) -> Result<Product, RepoError>;
    async fn list(&self) -> Result<Vec<Product>, RepoError>;
    async fn get(&self, id: &str) -> Result<Product, RepoError>;
    async fn update(&self, id: &str, patch: NewProduct) -> Result<Product, RepoError>;
    async fn delete(&self, id: &str) -> Result<(), RepoError>;
    /// Atomically adjust stock by `delta` (signed). Returns the new product.
    /// Implementation MUST persist a `StockMovement` row alongside the update.
    async fn adjust_stock(
        &self,
        product_id: &str,
        kind: MovementKind,
        qty: i32,
        reason: &str,
    ) -> Result<(Product, StockMovement), RepoError>;
}

/// Stored product image payloads (base64 data). `thumb` is inline in lists;
/// `xl` is the optimized ≤1 MB zoom image; `original` is the preserved source
/// loaded only when the user zooms further.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct StoredImage {
    pub product_id: String,
    pub thumb: String,
    pub xl: String,
    pub original: Option<String>,
    pub mime_original: Option<String>,
    pub thumb_bytes: i64,
    pub xl_bytes: i64,
    pub original_bytes: i64,
}

/// Persistence port for product images (keyed by product id).
#[async_trait]
pub trait ProductImageRepo: Send + Sync {
    async fn put(&self, img: &StoredImage) -> Result<(), RepoError>;
    async fn get(&self, product_id: &str) -> Result<Option<StoredImage>, RepoError>;
    /// Product ids that currently have an image (used by the UI to avoid
    /// requesting thumbnails that do not exist).
    async fn list_ids(&self) -> Result<Vec<String>, RepoError>;
}

/// Persistence port for stock movements.
#[async_trait]
pub trait MovementLog: Send + Sync {
    async fn append(&self, m: NewMovement) -> Result<StockMovement, RepoError>;
    async fn list_for_product(&self, product_id: &str) -> Result<Vec<StockMovement>, RepoError>;
}

/// Operational backup/restore port (P4). The dump bytes are backend-specific;
/// the flow envelope records format + version + backend name, and the adapter
/// validates before replacing the live store. Cloud adapters (managed DB
/// snapshots, object storage) implement this same trait.
#[async_trait]
pub trait BackupStore: Send + Sync {
    fn backend(&self) -> &'static str;
    async fn export(&self) -> Result<Vec<u8>, RepoError>;
    /// Validate `bytes` fully, then replace the store with the dump.
    async fn import(&self, bytes: &[u8]) -> Result<(), RepoError>;
}

/// Wall-clock abstraction so use cases stay deterministic in tests.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// Persistence port for categories (id = slug).
#[async_trait]
pub trait CategoryRepo: Send + Sync {
    async fn list(&self) -> Result<Vec<Category>, RepoError>;
    async fn create(&self, new: NewCategory) -> Result<Category, RepoError>;
    async fn get(&self, slug: &str) -> Result<Category, RepoError>;
    async fn delete(&self, slug: &str) -> Result<(), RepoError>;
}

/// Persistence port for suppliers (id = slugified name).
#[async_trait]
pub trait SupplierRepo: Send + Sync {
    async fn list(&self) -> Result<Vec<Supplier>, RepoError>;
    async fn create(&self, new: NewSupplier) -> Result<Supplier, RepoError>;
    async fn get(&self, id: &str) -> Result<Supplier, RepoError>;
    async fn delete(&self, id: &str) -> Result<(), RepoError>;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Harness persistence: receipts (idempotency + undo), audit trail, tasks and
/// resource leases. One adapter per store; the flow never touches storage.
#[async_trait]
pub trait HarnessStore: Send + Sync {
    async fn receipt_by_key(&self, key: &str) -> Result<Option<Receipt>, RepoError>;
    async fn receipt_by_id(&self, id: &str) -> Result<Option<Receipt>, RepoError>;
    /// Insert or replace a receipt (replace happens on undo: `rolled_back` flag).
    async fn save_receipt(&self, receipt: &Receipt) -> Result<(), RepoError>;
    async fn append_audit(&self, entry: &AuditEntry) -> Result<(), RepoError>;
    async fn list_audits(&self) -> Result<Vec<AuditEntry>, RepoError>;
    async fn save_task(&self, task: &Task) -> Result<(), RepoError>;
    async fn list_tasks(&self) -> Result<Vec<Task>, RepoError>;
    async fn get_task(&self, id: &str) -> Result<Task, RepoError>;
    // T45: decision packages + decision memory.
    async fn save_package(&self, pkg: &DecisionPackage) -> Result<(), RepoError>;
    async fn get_package(&self, id: &str) -> Result<Option<DecisionPackage>, RepoError>;
    async fn list_packages(&self) -> Result<Vec<DecisionPackage>, RepoError>;
    async fn append_decision(&self, entry: &DecisionMemoryEntry) -> Result<(), RepoError>;
    async fn list_decisions(&self) -> Result<Vec<DecisionMemoryEntry>, RepoError>;
    /// Atomically acquire the lease on `resource`. `Ok(None)` means another
    /// holder has an active (unexpired) lease — caller must return 409.
    async fn acquire_lease(
        &self,
        resource: &str,
        holder: &str,
        task_id: Option<&str>,
        now: DateTime<Utc>,
        ttl_secs: i64,
    ) -> Result<Option<Lease>, RepoError>;
    /// Release only if `holder` still owns the lease. Missing/other-holder is a no-op.
    async fn release_lease(&self, resource: &str, holder: &str) -> Result<(), RepoError>;
    async fn get_lease(&self, resource: &str) -> Result<Option<Lease>, RepoError>;
}

/// Swappable decision model (D15 / SPEC C24). Answers typed questions with
/// calibrated probabilities. Adapters: rules floor, hosted/local model over
/// HTTP (d1.3-ultra, Decider Flash, Ollama, custom API).
#[async_trait]
pub trait DecisionModel: Send + Sync {
    fn name(&self) -> &str;
    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, DecisionError>;
}

/// External task tracker mirror (T39: task queue as `br` issues).
///
/// The harness state lives in `HarnessStore`; the tracker is a best-effort mirror
/// so a missing `br` binary never blocks a local task.
#[async_trait]
pub trait TaskTracker: Send + Sync {
    /// Create an issue for a task and return its external id.
    async fn track(&self, title: &str) -> Result<String, RepoError>;
    /// Mirror a computed state transition (claim / comment / close).
    async fn update(&self, external_id: &str, state: TaskState) -> Result<(), RepoError>;
}
