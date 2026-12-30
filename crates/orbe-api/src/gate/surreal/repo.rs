//! SurrealDB-backed `ProductRepo` implementation.
//!
//! Maps between core `Product` (id = record key string) and SurrealDB
//! `product` table. Field names align 1:1 with `Inventory.surql`.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::engine::local::Db;
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue};
use surrealdb::Surreal;

use super::super::ports::{MovementLog, ProductRepo, RepoError};
use crate::core::{MovementKind, NewMovement, NewProduct, Product, StockMovement};

/// Row shape persisted to SurrealDB. The `id` field is the record's RecordId.
#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct ProductRow {
    id: RecordId,
    sku: String,
    name: String,
    price: i64,
    stock: i32,
    #[serde(default)]
    min_stock: i32,
    #[serde(default)]
    category: Option<RecordId>,
    #[serde(default)]
    supplier: Option<RecordId>,
    #[serde(default = "default_now")]
    created_at: DateTime<Utc>,
    #[serde(default = "default_now")]
    updated_at: DateTime<Utc>,
}

fn default_now() -> DateTime<Utc> {
    Utc::now()
}

impl ProductRow {
    fn into_core(self) -> Product {
        let key = id_key(&self.id);
        Product {
            id: key,
            sku: self.sku,
            name: self.name,
            price_cents: self.price,
            stock: self.stock,
            min_stock: self.min_stock,
            category: self.category.as_ref().map(id_key),
            supplier: self.supplier.as_ref().map(id_key),
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

/// Extract just the key portion of a RecordId (e.g. "BEAN-1" from `product:BEAN-1`).
/// For our SKUs the key is always a String variant; any other variant falls back
/// to a debug-format of the key.
pub(super) fn id_key(rid: &RecordId) -> String {
    match &rid.key {
        RecordIdKey::String(s) => s.clone(),
        other => format!("{:?}", other),
    }
}

fn rid(sku: &str) -> RecordId {
    RecordId::new("product", sku)
}

#[derive(Clone)]
pub struct SurrealProductRepo {
    db: Arc<Surreal<Db>>,
    log: Arc<super::SurrealMovementLog>,
}

impl SurrealProductRepo {
    pub fn new(db: Arc<Surreal<Db>>, log: Arc<super::SurrealMovementLog>) -> Self {
        Self { db, log }
    }
}

#[async_trait]
impl ProductRepo for SurrealProductRepo {
    async fn create(&self, p: NewProduct) -> Result<Product, RepoError> {
        // Parametric query (V8): record links via `type::record(..., $binding)`,
        // never interpolated values. Optional links are static fragments.
        let mut sets = vec![
            "sku = $sku",
            "name = $name",
            "price = $price",
            "stock = $stock",
            "min_stock = $min_stock",
        ];
        if p.category.is_some() {
            sets.push("category = type::record('category', $category)");
        }
        if p.supplier.is_some() {
            sets.push("supplier = type::record('supplier', $supplier)");
        }
        let sql = format!(
            "CREATE type::record('product', $sku) SET {} RETURN *",
            sets.join(", ")
        );
        let mut q = self
            .db
            .query(sql)
            .bind(("sku", p.sku.clone()))
            .bind(("name", p.name.clone()))
            .bind(("price", p.price_cents))
            .bind(("stock", p.stock))
            .bind(("min_stock", p.min_stock));
        if let Some(c) = &p.category {
            q = q.bind(("category", c.clone()));
        }
        if let Some(s) = &p.supplier {
            q = q.bind(("supplier", s.clone()));
        }
        let row: Option<ProductRow> = q.await.map_err(map_db_err)?.take(0).map_err(map_db_err)?;
        match row {
            Some(r) => Ok(r.into_core()),
            None => self.get(&p.sku).await,
        }
    }

    async fn list(&self) -> Result<Vec<Product>, RepoError> {
        let rows: Vec<ProductRow> = self.db.select("product").await.map_err(map_db_err)?;
        Ok(rows.into_iter().map(ProductRow::into_core).collect())
    }

    async fn get(&self, id: &str) -> Result<Product, RepoError> {
        let row: Option<ProductRow> = self.db.select(rid(id)).await.map_err(map_db_err)?;
        row.map(ProductRow::into_core)
            .ok_or_else(|| RepoError::NotFound(format!("product:{id}")))
    }

    async fn update(&self, id: &str, patch: NewProduct) -> Result<Product, RepoError> {
        // Use a query (not .content()) so SurrealDB computes `time::now()` itself
        // — serde_json serializes chrono DateTime as ISO string, which SCHEMAFULL
        // datetime fields reject.
        let mut sets = vec![
            "name = $name",
            "price = $price",
            "stock = $stock",
            "min_stock = $min_stock",
            "updated_at = time::now()",
        ];
        if patch.category.is_some() {
            sets.push("category = type::record('category', $category)");
        } else {
            sets.push("category = NONE");
        }
        if patch.supplier.is_some() {
            sets.push("supplier = type::record('supplier', $supplier)");
        } else {
            sets.push("supplier = NONE");
        }
        let sql = format!(
            "UPDATE type::record('product', $id) SET {} RETURN *",
            sets.join(", ")
        );
        let mut q = self
            .db
            .query(sql)
            .bind(("id", id.to_string()))
            .bind(("name", patch.name.clone()))
            .bind(("price", patch.price_cents))
            .bind(("stock", patch.stock))
            .bind(("min_stock", patch.min_stock));
        if let Some(c) = &patch.category {
            q = q.bind(("category", c.clone()));
        }
        if let Some(s) = &patch.supplier {
            q = q.bind(("supplier", s.clone()));
        }
        let row: Option<ProductRow> = q.await.map_err(map_db_err)?.take(0).map_err(map_db_err)?;
        row.map(ProductRow::into_core)
            .ok_or_else(|| RepoError::NotFound(format!("product:{id}")))
    }

    async fn delete(&self, id: &str) -> Result<(), RepoError> {
        let _: Option<ProductRow> = self.db.delete(rid(id)).await.map_err(map_db_err)?;
        Ok(())
    }

    async fn adjust_stock(
        &self,
        product_id: &str,
        kind: MovementKind,
        qty: i32,
        reason: &str,
    ) -> Result<(Product, StockMovement), RepoError> {
        // Two-step: read → write + append. Acceptable for MVP single-writer.
        // Phase 3 should wrap in `db.query(... BEGIN/COMMIT)` for atomicity.
        let row: Option<ProductRow> = self.db.select(rid(product_id)).await.map_err(map_db_err)?;
        let mut row = row.ok_or_else(|| RepoError::NotFound(format!("product:{product_id}")))?;
        let new_stock = row
            .stock
            .checked_add(qty)
            .ok_or_else(|| RepoError::Backend("stock overflow".into()))?;
        if new_stock < 0 {
            return Err(RepoError::Backend(format!(
                "stock would go negative (current={}, delta={})",
                row.stock, qty
            )));
        }
        row.stock = new_stock;

        // Query (not .merge()) so SurrealDB computes `time::now()` itself —
        // serde_json DateTime → ISO string is rejected by SCHEMAFULL datetime.
        let _updated: Option<ProductRow> = self
            .db
            .query(
                "UPDATE type::record('product', $id) SET stock = $stock, \
                 updated_at = time::now() RETURN *",
            )
            .bind(("id", product_id.to_string()))
            .bind(("stock", new_stock))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;

        let mv = MovementLog::append(
            self.log.as_ref(),
            NewMovement {
                product_id: product_id.into(),
                kind,
                qty,
                reason: reason.into(),
            },
        )
        .await?;
        Ok((row.into_core(), mv))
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
