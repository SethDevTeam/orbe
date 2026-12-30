//! Gate · SurrealDB adapter.
//!
//! Wraps the in-process `surrealdb::Surreal<Db>` engine for Phase 2.
//! Phase 3 may swap to a remote `Ws` engine without touching flow/wire/ui.

pub mod backup;
pub mod catalog;
pub mod connect;
pub mod harness;
pub mod image;
pub mod log;
pub mod repo;
pub mod seed;

pub use backup::SurrealBackupStore;
pub use catalog::{SurrealCategoryRepo, SurrealSupplierRepo};
pub use connect::open;
pub use harness::SurrealHarnessStore;
pub use image::SurrealProductImageRepo;
pub use log::SurrealMovementLog;
pub use repo::SurrealProductRepo;
pub use seed::apply_file as apply_seed_file;
