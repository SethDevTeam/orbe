//! SurrealDB-backed `CategoryRepo` and `SupplierRepo`.
//!
//! Category ids are slugs (the natural key). Supplier ids are slugified names;
//! `nit` stays optional and unique when set.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use surrealdb::engine::local::Db;
use surrealdb::types::{RecordId, SurrealValue};
use surrealdb::Surreal;

use super::super::ports::{CategoryRepo, RepoError, SupplierRepo};
use super::repo::id_key;
use crate::core::{Category, NewCategory, NewSupplier, Supplier};

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct CategoryRow {
    id: RecordId,
    slug: String,
    name: String,
}

impl CategoryRow {
    fn into_core(self) -> Category {
        Category {
            id: id_key(&self.id),
            slug: self.slug,
            name: self.name,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct SupplierRow {
    id: RecordId,
    name: String,
    #[serde(default)]
    nit: Option<String>,
}

impl SupplierRow {
    fn into_core(self) -> Supplier {
        Supplier {
            id: id_key(&self.id),
            name: self.name,
            nit: self.nit,
        }
    }
}

#[derive(Clone)]
pub struct SurrealCategoryRepo {
    db: Arc<Surreal<Db>>,
}

impl SurrealCategoryRepo {
    pub fn new(db: Arc<Surreal<Db>>) -> Self {
        Self { db }
    }
}

#[async_trait]
impl CategoryRepo for SurrealCategoryRepo {
    async fn list(&self) -> Result<Vec<Category>, RepoError> {
        let rows: Vec<CategoryRow> = self
            .db
            .query("SELECT * FROM category ORDER BY name ASC")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(rows.into_iter().map(CategoryRow::into_core).collect())
    }

    async fn create(&self, new: NewCategory) -> Result<Category, RepoError> {
        let row: Option<CategoryRow> = self
            .db
            .query("CREATE type::record('category', $slug) SET slug = $slug, name = $name RETURN *")
            .bind(("slug", new.slug.clone()))
            .bind(("name", new.name.clone()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        row.map(CategoryRow::into_core)
            .ok_or_else(|| RepoError::Backend("category insert returned nothing".into()))
    }

    async fn get(&self, slug: &str) -> Result<Category, RepoError> {
        let mut res = self
            .db
            .query("SELECT * FROM type::record('category', $slug)")
            .bind(("slug", slug.to_string()))
            .await
            .map_err(map_db_err)?;
        let row: Option<CategoryRow> = res.take(0).map_err(map_db_err)?;
        row.map(CategoryRow::into_core)
            .ok_or_else(|| RepoError::NotFound(format!("category:{slug}")))
    }

    async fn delete(&self, slug: &str) -> Result<(), RepoError> {
        self.get(slug).await?;
        let _: Option<CategoryRow> = self
            .db
            .query("DELETE type::record('category', $slug)")
            .bind(("slug", slug.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct SurrealSupplierRepo {
    db: Arc<Surreal<Db>>,
}

impl SurrealSupplierRepo {
    pub fn new(db: Arc<Surreal<Db>>) -> Self {
        Self { db }
    }
}

/// Stable id from a supplier name: lowercase ascii alphanumerics joined by `-`.
pub(super) fn supplier_key(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "supplier".to_string()
    } else {
        trimmed
    }
}

#[async_trait]
impl SupplierRepo for SurrealSupplierRepo {
    async fn list(&self) -> Result<Vec<Supplier>, RepoError> {
        let rows: Vec<SupplierRow> = self
            .db
            .query("SELECT * FROM supplier ORDER BY name ASC")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(rows.into_iter().map(SupplierRow::into_core).collect())
    }

    async fn create(&self, new: NewSupplier) -> Result<Supplier, RepoError> {
        let id = supplier_key(&new.name);
        let row: Option<SupplierRow> = self
            .db
            .query("CREATE type::record('supplier', $id) SET name = $name, nit = $nit RETURN *")
            .bind(("id", id.clone()))
            .bind(("name", new.name.clone()))
            .bind(("nit", new.nit.clone()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        row.map(SupplierRow::into_core)
            .ok_or_else(|| RepoError::Backend("supplier insert returned nothing".into()))
    }

    async fn get(&self, id: &str) -> Result<Supplier, RepoError> {
        let mut res = self
            .db
            .query("SELECT * FROM type::record('supplier', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(map_db_err)?;
        let row: Option<SupplierRow> = res.take(0).map_err(map_db_err)?;
        row.map(SupplierRow::into_core)
            .ok_or_else(|| RepoError::NotFound(format!("supplier:{id}")))
    }

    async fn delete(&self, id: &str) -> Result<(), RepoError> {
        self.get(id).await?;
        let _: Option<SupplierRow> = self
            .db
            .query("DELETE type::record('supplier', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::supplier_key;

    #[test]
    fn supplier_key_slugifies() {
        assert_eq!(supplier_key("Distribuidora Norte"), "distribuidora-norte");
        assert_eq!(supplier_key("  Ñandú & Cía  "), "and-c-a");
        assert_eq!(supplier_key("!!!"), "supplier");
    }
}
