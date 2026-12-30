//! Orbe · Flow use cases.
//!
//! Pure orchestration: validate input, call ports, return output. No I/O,
//! no framework. Wire (REST) and UI (`#[server]`) both call into here.
//!
//! V6: error mapping lives in `wire::inventory` (REST) and `ui::server_fns`
//! (Dioxus), not here.

pub mod catalog;
pub mod inventory;

pub use catalog::{
    create_category, create_supplier, delete_category, delete_supplier, list_categories,
    list_suppliers,
};
pub use inventory::{
    adjust_stock, create_product, delete_product, get_product, list_products, low_stock_alerts,
    search_products, update_product, FlowError,
};
