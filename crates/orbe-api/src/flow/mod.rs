//! Orbe · Flow use cases.
//!
//! Pure orchestration: validate input, call ports, return output. No I/O,
//! no framework. Wire (REST) and UI (`#[server]`) both call into here.
//!
//! V6: error mapping lives in `wire::inventory` (REST) and `ui::server_fns`
//! (Dioxus), not here.

pub mod assistant;
pub mod backup;
pub mod catalog;
pub mod context;
pub mod decision;
pub mod dirty;
pub mod help;
pub mod home;
pub mod inventory;

pub use assistant::{
    apply_stock_adjustment, get_receipt, get_task, list_audits, list_tasks, submit_task,
    undo_receipt, update_task_facts,
};
pub use catalog::{
    create_category, create_supplier, delete_category, delete_supplier, list_categories,
    list_suppliers,
};
pub use context::{capture_context, context_scope, ContextRequest};
pub use decision::{decide, DecisionOutcome};
pub use dirty::detect_dirty_data;
pub use help::{answer_help, suggest_help, HelpSuggestRequest};
pub use home::{build_home, create_package, resolve_decision_package, HomeView};
pub use inventory::{
    adjust_stock, create_product, delete_product, get_product, list_image_ids, list_products,
    low_stock_alerts, search_products, update_product, FlowError,
};
