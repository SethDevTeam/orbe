//! SurrealDB-backed `ProductImageRepo` (`product_image` table, id = product id).

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use surrealdb::engine::local::Db;
use surrealdb::types::{RecordId, SurrealValue};
use surrealdb::Surreal;

use super::super::ports::{ProductImageRepo, RepoError, StoredImage};

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct IdRow {
    id: RecordId,
}

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
struct ImageRow {
    id: RecordId,
    thumb: String,
    xl: String,
    original: Option<String>,
    mime_original: Option<String>,
    #[serde(default)]
    thumb_bytes: i64,
    #[serde(default)]
    xl_bytes: i64,
    #[serde(default)]
    original_bytes: i64,
}

impl ImageRow {
    fn into_core(self, product_id: &str) -> StoredImage {
        StoredImage {
            product_id: product_id.to_string(),
            thumb: self.thumb,
            xl: self.xl,
            original: self.original,
            mime_original: self.mime_original,
            thumb_bytes: self.thumb_bytes,
            xl_bytes: self.xl_bytes,
            original_bytes: self.original_bytes,
        }
    }
}

#[derive(Clone)]
pub struct SurrealProductImageRepo {
    db: Arc<Surreal<Db>>,
}

impl SurrealProductImageRepo {
    pub fn new(db: Arc<Surreal<Db>>) -> Self {
        Self { db }
    }
}

fn map_db_err(e: surrealdb::Error) -> RepoError {
    RepoError::Backend(e.to_string())
}

#[async_trait]
impl ProductImageRepo for SurrealProductImageRepo {
    async fn put(&self, img: &StoredImage) -> Result<(), RepoError> {
        let existing: Option<ImageRow> = self
            .db
            .query("SELECT * FROM type::record('product_image', $id)")
            .bind(("id", img.product_id.clone()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        let stmt = if existing.is_some() {
            "UPDATE type::record('product_image', $id) SET thumb=$thumb, xl=$xl, original=$original, \
             mime_original=$mime, thumb_bytes=$tb, xl_bytes=$xb, original_bytes=$ob"
        } else {
            "CREATE type::record('product_image', $id) SET thumb=$thumb, xl=$xl, original=$original, \
             mime_original=$mime, thumb_bytes=$tb, xl_bytes=$xb, original_bytes=$ob"
        };
        self.db
            .query(stmt)
            .bind(("id", img.product_id.clone()))
            .bind(("thumb", img.thumb.clone()))
            .bind(("xl", img.xl.clone()))
            .bind(("original", img.original.clone()))
            .bind(("mime", img.mime_original.clone()))
            .bind(("tb", img.thumb_bytes))
            .bind(("xb", img.xl_bytes))
            .bind(("ob", img.original_bytes))
            .await
            .map_err(map_db_err)?;
        Ok(())
    }

    async fn get(&self, product_id: &str) -> Result<Option<StoredImage>, RepoError> {
        let row: Option<ImageRow> = self
            .db
            .query("SELECT * FROM type::record('product_image', $id)")
            .bind(("id", product_id.to_string()))
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(row.map(|r| r.into_core(product_id)))
    }

    async fn list_ids(&self) -> Result<Vec<String>, RepoError> {
        let rows: Vec<IdRow> = self
            .db
            .query("SELECT id FROM product_image")
            .await
            .map_err(map_db_err)?
            .take(0)
            .map_err(map_db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| super::repo::id_key(&r.id))
            .collect())
    }
}
