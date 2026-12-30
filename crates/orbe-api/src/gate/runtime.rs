//! Runtime · owns the SurrealDB handle and exposes the adapters.
//!
//! Single instance per process. Cloning is cheap (Arc internally).

use std::sync::Arc;

use surrealdb::engine::local::Db;
use surrealdb::Surreal;

use super::hex::HexTranscriber;
use super::memory::MemoryTaskTracker;
use super::ports::{BackupStore, DecisionModel, TaskTracker};
use super::rules_model::RulesDecisionModel;
use super::surreal::{
    open, SurrealBackupStore, SurrealCategoryRepo, SurrealHarnessStore, SurrealMovementLog,
    SurrealProductImageRepo, SurrealProductRepo, SurrealSupplierRepo,
};
use super::tracker::BrTaskTracker;
use crate::core::{AppContext, ContextCache, StockMovement, CONTEXT_TTL_SECS};
use chrono::{DateTime, Utc};
use std::sync::Mutex;

/// Concrete adapters backed by one shared SurrealDB handle.
#[derive(Clone)]
pub struct Runtime {
    pub products: Arc<SurrealProductRepo>,
    pub movements: Arc<SurrealMovementLog>,
    pub categories: Arc<SurrealCategoryRepo>,
    pub suppliers: Arc<SurrealSupplierRepo>,
    pub harness: Arc<SurrealHarnessStore>,
    pub images: Arc<SurrealProductImageRepo>,
    /// `br` mirror when `ORBE_TASK_QUEUE=br`; local no-op ids otherwise.
    pub tracker: Arc<dyn TaskTracker>,
    /// D15 decision model from env (`ORBE_DECISION_PROVIDER`), rules by default.
    pub decision: Arc<dyn DecisionModel>,
    /// Always-available rules floor used when `decision` errors or misbehaves.
    pub decision_fallback: Arc<dyn DecisionModel>,
    /// Local voice dictation bridge (Hex CLI).
    pub hex: HexTranscriber,
    /// D14 snapshot cache: fresh for `CONTEXT_TTL_SECS`, invalidated on any mutation.
    context_cache: Arc<Mutex<ContextCache>>,
    /// P4 operational backup/restore adapter (swappable per backend).
    pub backup: Arc<dyn BackupStore>,
    pub db: Arc<Surreal<Db>>,
}

impl Runtime {
    /// Cached app-context snapshot if still fresh for `scope` (`route|search`).
    pub fn cached_context(&self, scope: &str, now: DateTime<Utc>) -> Option<AppContext> {
        self.context_cache
            .lock()
            .unwrap()
            .fresh(scope, now, CONTEXT_TTL_SECS)
            .cloned()
    }

    pub fn store_context(&self, scope: &str, ctx: AppContext) {
        self.context_cache.lock().unwrap().store(scope, ctx);
    }

    /// Domain event hook: mutations invalidate the cached snapshot.
    pub fn invalidate_context(&self) {
        self.context_cache.lock().unwrap().invalidate();
    }
}

impl Runtime {
    /// Open an in-memory SurrealDB, apply schema, return ready-to-use adapters.
    ///
    /// With `ORBE_SEED=1` the committed `database/seeds/inventory.toon` fixture is
    /// loaded too (`just seed`). Seeding is idempotent — records that already exist
    /// are left alone.
    pub async fn boot() -> Result<Self, surrealdb::Error> {
        let db = open().await?;
        if std::env::var("ORBE_SEED").is_ok_and(|v| v == "1") {
            const SEED: &str = include_str!("../../../../database/seeds/inventory.toon");
            match super::surreal::apply_seed_file(&db, SEED).await {
                Ok(n) => tracing::info!(rows = n, "seed loaded"),
                Err(e) => tracing::warn!(error = %e, "seed failed"),
            }
        }
        Ok(Self::from_handle(db))
    }

    /// Wrap an existing handle (useful in tests after applying fixtures).
    pub fn from_handle(db: Arc<Surreal<Db>>) -> Self {
        let movements = Arc::new(SurrealMovementLog::new(db.clone()));
        let products = Arc::new(SurrealProductRepo::new(db.clone(), movements.clone()));
        let categories = Arc::new(SurrealCategoryRepo::new(db.clone()));
        let suppliers = Arc::new(SurrealSupplierRepo::new(db.clone()));
        let harness = Arc::new(SurrealHarnessStore::new(db.clone()));
        let images = Arc::new(SurrealProductImageRepo::new(db.clone()));
        let backup: Arc<dyn BackupStore> = Arc::new(SurrealBackupStore::new(db.clone()));
        let tracker: Arc<dyn TaskTracker> =
            if std::env::var("ORBE_TASK_QUEUE").is_ok_and(|v| v == "br") {
                Arc::new(BrTaskTracker)
            } else {
                Arc::new(MemoryTaskTracker::default())
            };
        let decision = super::decision::from_env();
        let decision_fallback: Arc<dyn DecisionModel> = Arc::new(RulesDecisionModel::new());
        Self {
            products,
            movements,
            categories,
            suppliers,
            harness,
            images,
            tracker,
            decision,
            decision_fallback,
            hex: HexTranscriber::from_env(),
            context_cache: Arc::new(Mutex::new(ContextCache::new())),
            backup,
            db,
        }
    }
}

// Re-export `apply_schema` so the smoke-test binary can call it directly.
pub use super::apply_schema as reapply_schema;

// Re-export the result types so flow/wire don't need to import deeper.
pub type ProductRepoHandle = Arc<SurrealProductRepo>;
pub type MovementLogHandle = Arc<SurrealMovementLog>;

// Helper: ergonomic append from a NewMovement value.
impl SurrealMovementLog {
    pub async fn append_from(
        &self,
        m: crate::core::NewMovement,
    ) -> Result<StockMovement, super::ports::RepoError> {
        use super::ports::MovementLog;
        MovementLog::append(self, m).await
    }
}
