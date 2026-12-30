//! Catalog use cases — categories and suppliers.
//!
//! Same contract shape as `flow::inventory`: validate at the boundary, call the
//! port, translate to `FlowError`. Delete is a read-then-delete so a missing
//! record is a 404 (B4), never a silent success.

use crate::core::{Category, NewCategory, NewSupplier, Supplier};
use crate::gate::{CategoryRepo, SupplierRepo};

use super::inventory::FlowError;

pub async fn create_category(
    repo: &dyn CategoryRepo,
    new: NewCategory,
) -> Result<Category, FlowError> {
    new.validate()?;
    Ok(repo.create(new).await?)
}

pub async fn list_categories(repo: &dyn CategoryRepo) -> Result<Vec<Category>, FlowError> {
    Ok(repo.list().await?)
}

pub async fn delete_category(repo: &dyn CategoryRepo, slug: &str) -> Result<(), FlowError> {
    repo.get(slug).await?;
    Ok(repo.delete(slug).await?)
}

pub async fn create_supplier(
    repo: &dyn SupplierRepo,
    new: NewSupplier,
) -> Result<Supplier, FlowError> {
    new.validate()?;
    Ok(repo.create(new).await?)
}

pub async fn list_suppliers(repo: &dyn SupplierRepo) -> Result<Vec<Supplier>, FlowError> {
    Ok(repo.list().await?)
}

pub async fn delete_supplier(repo: &dyn SupplierRepo, id: &str) -> Result<(), FlowError> {
    repo.get(id).await?;
    Ok(repo.delete(id).await?)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;
    use crate::gate::RepoError;

    #[derive(Default)]
    struct FakeCategories(Mutex<Vec<Category>>);

    #[async_trait]
    impl CategoryRepo for FakeCategories {
        async fn list(&self) -> Result<Vec<Category>, RepoError> {
            Ok(self.0.lock().unwrap().clone())
        }
        async fn create(&self, new: NewCategory) -> Result<Category, RepoError> {
            let c = Category {
                id: new.slug.clone(),
                slug: new.slug,
                name: new.name,
            };
            self.0.lock().unwrap().push(c.clone());
            Ok(c)
        }
        async fn get(&self, slug: &str) -> Result<Category, RepoError> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .find(|c| c.slug == slug)
                .cloned()
                .ok_or_else(|| RepoError::NotFound(format!("category:{slug}")))
        }
        async fn delete(&self, slug: &str) -> Result<(), RepoError> {
            self.0.lock().unwrap().retain(|c| c.slug != slug);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeSuppliers(Mutex<Vec<Supplier>>);

    #[async_trait]
    impl SupplierRepo for FakeSuppliers {
        async fn list(&self) -> Result<Vec<Supplier>, RepoError> {
            Ok(self.0.lock().unwrap().clone())
        }
        async fn create(&self, new: NewSupplier) -> Result<Supplier, RepoError> {
            let s = Supplier {
                id: new.name.to_lowercase().replace(' ', "-"),
                name: new.name,
                nit: new.nit,
            };
            self.0.lock().unwrap().push(s.clone());
            Ok(s)
        }
        async fn get(&self, id: &str) -> Result<Supplier, RepoError> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .find(|s| s.id == id)
                .cloned()
                .ok_or_else(|| RepoError::NotFound(format!("supplier:{id}")))
        }
        async fn delete(&self, id: &str) -> Result<(), RepoError> {
            self.0.lock().unwrap().retain(|s| s.id != id);
            Ok(())
        }
    }

    #[tokio::test]
    async fn create_category_validates_slug() {
        let repo = FakeCategories::default();
        let bad = NewCategory {
            slug: "Bebidas".into(),
            name: "Bebidas".into(),
        };
        assert!(create_category(&repo, bad).await.is_err());
        assert!(list_categories(&repo).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn category_roundtrip_and_delete() {
        let repo = FakeCategories::default();
        let c = create_category(
            &repo,
            NewCategory {
                slug: "bebidas".into(),
                name: "Bebidas".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(c.id, "bebidas");
        assert_eq!(list_categories(&repo).await.unwrap().len(), 1);
        delete_category(&repo, "bebidas").await.unwrap();
        assert!(matches!(
            delete_category(&repo, "bebidas").await,
            Err(FlowError::Repo(RepoError::NotFound(_)))
        ));
    }

    #[tokio::test]
    async fn supplier_roundtrip_and_missing_delete() {
        let repo = FakeSuppliers::default();
        let s = create_supplier(
            &repo,
            NewSupplier {
                name: "Distribuidora Norte".into(),
                nit: Some("900123456".into()),
            },
        )
        .await
        .unwrap();
        assert_eq!(s.id, "distribuidora-norte");
        assert_eq!(list_suppliers(&repo).await.unwrap().len(), 1);
        delete_supplier(&repo, &s.id).await.unwrap();
        assert!(matches!(
            delete_supplier(&repo, &s.id).await,
            Err(FlowError::Repo(RepoError::NotFound(_)))
        ));
    }
}
