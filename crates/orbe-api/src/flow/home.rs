//! Mission-control home use cases (T45): attention list, decision packages,
//! decision memory. Read-mostly; resolutions persist to the harness store.

use super::inventory::FlowError;
use crate::core::{
    build_attention, detect_anomalies, new_id, resolve_package, AttentionItem, DecisionMemoryEntry,
    DecisionPackage, DecisionStatus, DetectOptions, NewDecisionPackage, ResolveDecision,
};
use crate::gate::{Clock, HarnessStore, ProductRepo, RepoError};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct HomeView {
    pub attention: Vec<AttentionItem>,
    pub packages: Vec<DecisionPackage>,
    pub memory: Vec<DecisionMemoryEntry>,
}

/// Deterministic home snapshot: attention (low stock → dirty proposals →
/// needing-decision tasks) + packages + decision memory.
pub async fn build_home(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    opts: DetectOptions,
) -> Result<HomeView, FlowError> {
    let products_list = products.list().await?;
    let proposals = detect_anomalies(&products_list, &opts);
    let tasks = store.list_tasks().await?;
    Ok(HomeView {
        attention: build_attention(&products_list, &proposals, &tasks),
        packages: store.list_packages().await?,
        memory: store.list_decisions().await?,
    })
}

/// Create a pending decision package.
pub async fn create_package(
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    req: NewDecisionPackage,
) -> Result<DecisionPackage, FlowError> {
    req.validate().map_err(|reason| FlowError::Invalid {
        field: "package",
        reason,
    })?;
    let pkg = DecisionPackage {
        id: new_id("pkg"),
        question: req.question.trim().to_string(),
        options: req.options,
        recommendation: req.recommendation,
        risk: req.risk,
        status: DecisionStatus::Pending,
        resolved_choice: None,
        resolved_at: None,
        created_at: clock.now(),
    };
    store.save_package(&pkg).await?;
    Ok(pkg)
}

/// Resolve a pending package and append the decision to memory.
pub async fn resolve_decision_package(
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    package_id: &str,
    req: ResolveDecision,
) -> Result<(DecisionPackage, DecisionMemoryEntry), FlowError> {
    let mut pkg = store
        .get_package(package_id)
        .await?
        .ok_or_else(|| RepoError::NotFound(format!("package:{package_id}")))?;
    let was_pending = pkg.status == DecisionStatus::Pending;
    let entry = resolve_package(&mut pkg, &req, clock.now()).map_err(|reason| {
        if !was_pending {
            FlowError::Conflict(reason)
        } else {
            FlowError::Invalid {
                field: "decision",
                reason,
            }
        }
    })?;
    store.save_package(&pkg).await?;
    store.append_decision(&entry).await?;
    Ok((pkg, entry))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{DecisionOption, Product};
    use crate::gate::memory::MemoryHarnessStore;
    use crate::gate::SystemClock;
    use async_trait::async_trait;
    use chrono::Utc;

    struct FakeRepo(Vec<Product>);

    #[async_trait]
    impl ProductRepo for FakeRepo {
        async fn create(&self, _p: crate::core::NewProduct) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn list(&self) -> Result<Vec<Product>, RepoError> {
            Ok(self.0.clone())
        }
        async fn get(&self, _id: &str) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn update(
            &self,
            _id: &str,
            _patch: crate::core::NewProduct,
        ) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn delete(&self, _id: &str) -> Result<(), RepoError> {
            unimplemented!()
        }
        async fn adjust_stock(
            &self,
            _id: &str,
            _k: crate::core::MovementKind,
            _q: i32,
            _r: &str,
        ) -> Result<(Product, crate::core::StockMovement), RepoError> {
            unimplemented!()
        }
    }

    fn opt(key: &str) -> DecisionOption {
        DecisionOption {
            key: key.into(),
            label: key.into(),
            impact: "impact".into(),
            evidence: vec![],
            risk: "low".into(),
        }
    }

    #[tokio::test]
    async fn package_lifecycle_and_home_snapshot() {
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let now = Utc::now();
        let low = Product {
            id: "A1".into(),
            sku: "A1".into(),
            name: "Jabon".into(),
            price_cents: 100,
            stock: 1,
            min_stock: 5,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        };
        let repo = FakeRepo(vec![low]);

        let pkg = create_package(
            &store,
            &clock,
            NewDecisionPackage {
                question: "¿Reponer?".into(),
                options: vec![opt("reponer"), opt("ignorar")],
                recommendation: Some("reponer".into()),
                risk: "bajo".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(pkg.status, DecisionStatus::Pending);

        let home = build_home(&repo, &store, DetectOptions::default())
            .await
            .unwrap();
        assert_eq!(home.attention.len(), 1);
        assert_eq!(home.packages.len(), 1);
        assert!(home.memory.is_empty());

        let (resolved, entry) = resolve_decision_package(
            &store,
            &clock,
            &pkg.id,
            ResolveDecision {
                status: DecisionStatus::Approved,
                choice: Some("reponer".into()),
                actor: "ana".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(resolved.status, DecisionStatus::Approved);
        assert_eq!(entry.choice.as_deref(), Some("reponer"));

        let home = build_home(&repo, &store, DetectOptions::default())
            .await
            .unwrap();
        assert_eq!(home.memory.len(), 1);

        // Re-resolving conflicts (409).
        let err = resolve_decision_package(
            &store,
            &clock,
            &pkg.id,
            ResolveDecision {
                status: DecisionStatus::Deferred,
                choice: None,
                actor: "ana".into(),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, FlowError::Conflict(_)));
    }

    #[tokio::test]
    async fn invalid_package_is_422_and_missing_package_404() {
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let err = create_package(
            &store,
            &clock,
            NewDecisionPackage {
                question: " ".into(),
                options: vec![opt("a"), opt("b")],
                recommendation: None,
                risk: String::new(),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(
            err,
            FlowError::Invalid {
                field: "package",
                ..
            }
        ));

        let err = resolve_decision_package(
            &store,
            &clock,
            "nope",
            ResolveDecision {
                status: DecisionStatus::Deferred,
                choice: None,
                actor: "ana".into(),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, FlowError::Repo(RepoError::NotFound(_))));
    }
}
