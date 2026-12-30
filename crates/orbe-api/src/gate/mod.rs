//! Gate · hexagonal ports + adapters.
//!
//! V1: Wire (REST) and UI (`#[server]`) reach data ONLY through flow
//! use cases. Flow holds a `&dyn ProductRepo` / `&dyn MovementLog`.

pub mod memory;
pub mod ports;
pub mod rules_model;

#[cfg(feature = "server")]
pub mod auth;

#[cfg(feature = "server")]
pub mod images;

#[cfg(feature = "server")]
pub mod decision;

#[cfg(feature = "server")]
pub mod hex;

#[cfg(feature = "server")]
pub mod surreal;

#[cfg(feature = "server")]
pub mod runtime;

#[cfg(feature = "server")]
pub mod tracker;

pub use ports::{
    BackupStore, CategoryRepo, Clock, DecisionModel, HarnessStore, MovementLog, ProductImageRepo,
    ProductRepo, RepoError, StoredImage, SupplierRepo, SystemClock, TaskTracker,
};
pub use rules_model::RulesDecisionModel;

#[cfg(feature = "server")]
pub use runtime::Runtime;

#[cfg(feature = "server")]
use surrealdb::engine::local::Db;
#[cfg(feature = "server")]
use surrealdb::Surreal;

/// Idempotent schema bootstrap. Loads `database/schema/Inventory.surql`
/// at compile time and runs the whole script as one query (SurrealDB parses
/// multiple statements + line comments itself). Splitting on `;` ourselves
/// breaks when a `--` comment contains a `;`.
///
/// Path resolved relative to crate root (`crates/orbe-api`).
#[cfg(feature = "server")]
pub async fn apply_schema(db: &Surreal<Db>) -> Result<(), surrealdb::Error> {
    const SCHEMA: &str = include_str!("../../../../database/schema/Inventory.surql");
    let _ = db.query(SCHEMA).await?;
    Ok(())
}
