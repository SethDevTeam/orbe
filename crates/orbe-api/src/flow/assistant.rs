//! Assistant harness use cases.
//!
//! C19 (atomic task + verifiable rollback + receipt), C20 (deterministic
//! states), C21 (time budget), C25/V13 (leases), C16 (task queue).
//! Every mutation: validate → idempotency replay → lease → dry-run or apply →
//! verify → receipt/event/audit → release.

use chrono::{DateTime, Utc};

use super::inventory::FlowError;
use crate::core::{
    budget_warning, compute_task_state, new_id, AdjustStockInput, AuditEntry, Change, Event,
    EventPayload, MovementKind, NewMovement, Receipt, Task, TaskFacts, TaskRequest, TaskState,
    UndoAction, UndoHandle, UndoInput, LEASE_TTL_SECS,
};
use crate::gate::{Clock, HarnessStore, ProductRepo, TaskTracker};

fn require(field: &'static str, value: &str) -> Result<(), FlowError> {
    if value.trim().is_empty() {
        return Err(FlowError::Invalid {
            field,
            reason: "must not be empty".into(),
        });
    }
    Ok(())
}

/// Compensating inverse write used when a verified step fails midway.
async fn compensate(
    products: &dyn ProductRepo,
    product_id: &str,
    kind: MovementKind,
    qty: i32,
    reason: &str,
) -> Result<(), FlowError> {
    products
        .adjust_stock(product_id, kind.inverse(), -qty, reason)
        .await?;
    Ok(())
}

/// `inventory.adjust_stock` through the harness (C19/C21/C25).
///
/// * `dry_run = true` returns the receipt that *would* apply and writes nothing.
/// * Same `idempotency_key` replays the stored receipt without re-applying.
/// * Another active lease on `product:<id>` → `FlowError::Conflict` (409).
/// * The stock write is verified by re-read and compensated on failure.
pub async fn apply_stock_adjustment(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    input: AdjustStockInput,
) -> Result<Receipt, FlowError> {
    require("idempotency_key", &input.idempotency_key)?;
    require("actor", &input.actor)?;
    require("reason", &input.reason)?;
    NewMovement {
        product_id: input.product_id.clone(),
        kind: input.kind,
        qty: input.qty,
        reason: input.reason.clone(),
    }
    .validate()?;

    if let Some(existing) = store.receipt_by_key(&input.idempotency_key).await? {
        return Ok(existing);
    }

    let started = clock.now();
    let now = started;
    let current = products.get(&input.product_id).await?;
    if current.stock + input.qty < 0 {
        return Err(crate::core::DomainError::NegativeStock.into());
    }

    if input.dry_run {
        return Ok(build_receipt(
            &input,
            now,
            current.stock,
            current.stock + input.qty,
            None,
            true,
            0,
        ));
    }

    let resource = format!("product:{}", input.product_id);
    let holder = new_id("hold");
    let lease = store
        .acquire_lease(
            &resource,
            &holder,
            input.task_id.as_deref(),
            now,
            LEASE_TTL_SECS,
        )
        .await?;
    if lease.is_none() {
        return Err(FlowError::Conflict(format!("{resource} is leased")));
    }

    let result = apply_leased(products, store, clock, &input, now, current.stock, started).await;
    let _ = store.release_lease(&resource, &holder).await;
    result
}

async fn apply_leased(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    input: &AdjustStockInput,
    now: DateTime<Utc>,
    before: i32,
    started: DateTime<Utc>,
) -> Result<Receipt, FlowError> {
    let reason = input.reason.trim();
    let applied = products
        .adjust_stock(&input.product_id, input.kind, input.qty, reason)
        .await;

    let (updated, movement) = match applied {
        Ok(v) => v,
        Err(e) => {
            // The adapter may have written the stock update before failing on
            // the movement row: re-read and restore the receipt's `before`.
            if let Ok(after) = products.get(&input.product_id).await {
                if after.stock != before {
                    let _ = compensate(
                        products,
                        &input.product_id,
                        input.kind,
                        input.qty,
                        "compensation: failed adjustment",
                    )
                    .await;
                }
            }
            return Err(e.into());
        }
    };

    let expected = before + input.qty;
    let verified = products
        .get(&input.product_id)
        .await
        .map(|p| p.stock == expected && updated.stock == expected)
        .unwrap_or(false);
    if !verified {
        // Best effort: restore the pre-state so no half-applied write remains.
        let _ = products
            .adjust_stock(
                &input.product_id,
                input.kind.inverse(),
                -input.qty,
                "compensation: verification failed",
            )
            .await;
        return Err(FlowError::Verification(format!(
            "stock after adjustment is not {expected}"
        )));
    }

    let latency_ms = (clock.now() - started).num_milliseconds().max(0) as u64;
    let mut receipt = build_receipt(
        input,
        now,
        before,
        expected,
        Some(&movement.id),
        false,
        latency_ms,
    );
    // Link the event subject to the movement id (build_receipt uses a placeholder
    // for the dry-run path where no movement exists).
    if let Some(ev) = receipt.events.first_mut() {
        ev.payload.id = movement.id.clone();
    }

    if let Err(e) = store.save_receipt(&receipt).await {
        // Receipt not stored → idempotency replay is not blocked; undo the write.
        let _ = compensate(
            products,
            &input.product_id,
            input.kind,
            input.qty,
            "compensation: receipt save failed",
        )
        .await;
        return Err(e.into());
    }

    let audit = AuditEntry {
        id: new_id("audit"),
        at: now,
        actor: input.actor.clone(),
        op_name: "inventory.adjust_stock".into(),
        idempotency_key: input.idempotency_key.clone(),
        reason: input.reason.clone(),
        receipt_id: receipt.id.clone(),
        undo: receipt.undo.clone(),
    };
    if let Err(e) = store.append_audit(&audit).await {
        let _ = compensate(
            products,
            &input.product_id,
            input.kind,
            input.qty,
            "compensation: audit append failed",
        )
        .await;
        receipt.rolled_back = true;
        receipt.rolled_back_at = Some(now);
        let _ = store.save_receipt(&receipt).await;
        return Err(e.into());
    }

    Ok(receipt)
}

fn build_receipt(
    input: &AdjustStockInput,
    now: DateTime<Utc>,
    before: i32,
    after: i32,
    movement_id: Option<&str>,
    dry_run: bool,
    latency_ms: u64,
) -> Receipt {
    let receipt_id = new_id("rcpt");
    let undo = UndoHandle {
        receipt_id: receipt_id.clone(),
        action: UndoAction::AdjustStock {
            product_id: input.product_id.clone(),
            kind: input.kind.inverse(),
            qty: -input.qty,
        },
    };
    let event = Event {
        id: new_id("evt"),
        name: "inventory.stock_adjusted".into(),
        at: now,
        actor: input.actor.clone(),
        subject: input.product_id.clone(),
        payload: EventPayload {
            id: movement_id.unwrap_or("dry-run").to_string(),
            changed_fields: vec!["stock".into()],
        },
        receipt_id: receipt_id.clone(),
    };
    Receipt {
        id: receipt_id,
        op_name: "inventory.adjust_stock".into(),
        idempotency_key: input.idempotency_key.clone(),
        actor: input.actor.clone(),
        task_id: input.task_id.clone(),
        dry_run,
        applied_at: now,
        changes: vec![Change {
            field: "stock".into(),
            before: before.to_string(),
            after: after.to_string(),
        }],
        events: vec![event],
        undo,
        rolled_back: false,
        rolled_back_at: None,
        latency_ms,
    }
}

/// Inspect a stored receipt. `Ok(None)` when the id is unknown.
pub async fn get_receipt(store: &dyn HarnessStore, id: &str) -> Result<Option<Receipt>, FlowError> {
    Ok(store.receipt_by_id(id).await?)
}

/// List audit rows in write order.
pub async fn list_audits(store: &dyn HarnessStore) -> Result<Vec<AuditEntry>, FlowError> {
    Ok(store.list_audits().await?)
}

/// Verifiable rollback of an applied receipt (C19/V12).
///
/// Idempotent: an already-rolled-back receipt is returned unchanged. The
/// inverse movement is verified by re-read against the receipt's `before`.
pub async fn undo_receipt(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    receipt_id: &str,
    input: UndoInput,
) -> Result<Receipt, FlowError> {
    require("actor", &input.actor)?;
    require("reason", &input.reason)?;

    let mut receipt = store
        .receipt_by_id(receipt_id)
        .await?
        .ok_or_else(|| crate::gate::RepoError::NotFound(format!("receipt:{receipt_id}")))?;
    if receipt.dry_run {
        return Err(FlowError::Conflict("cannot undo a dry-run receipt".into()));
    }
    if receipt.rolled_back {
        return Ok(receipt);
    }

    let UndoAction::AdjustStock {
        product_id,
        kind,
        qty,
    } = receipt.undo.action.clone();
    NewMovement {
        product_id: product_id.clone(),
        kind,
        qty,
        reason: input.reason.clone(),
    }
    .validate()?;

    let now = clock.now();
    let resource = format!("product:{product_id}");
    let holder = new_id("hold");
    let lease = store
        .acquire_lease(
            &resource,
            &holder,
            receipt.task_id.as_deref(),
            now,
            LEASE_TTL_SECS,
        )
        .await?;
    if lease.is_none() {
        return Err(FlowError::Conflict(format!("{resource} is leased")));
    }

    let result = undo_leased(
        products,
        store,
        &mut receipt,
        &product_id,
        kind,
        qty,
        &input,
        now,
    )
    .await;
    let _ = store.release_lease(&resource, &holder).await;
    result
}

#[allow(clippy::too_many_arguments)]
async fn undo_leased(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    receipt: &mut Receipt,
    product_id: &str,
    kind: MovementKind,
    qty: i32,
    input: &UndoInput,
    now: DateTime<Utc>,
) -> Result<Receipt, FlowError> {
    let expected_before: i32 = receipt
        .changes
        .iter()
        .find(|c| c.field == "stock")
        .and_then(|c| c.before.parse().ok())
        .ok_or_else(|| FlowError::Verification("receipt has no stock change".into()))?;

    let reason = format!("undo {}: {}", receipt.id, input.reason.trim());
    let (_, movement) = products
        .adjust_stock(product_id, kind, qty, &reason)
        .await?;

    let after = products.get(product_id).await?.stock;
    if after != expected_before {
        // Restore the undone state (i.e. keep the original adjustment applied).
        let _ = products
            .adjust_stock(
                product_id,
                kind.inverse(),
                -qty,
                "compensation: undo verify failed",
            )
            .await;
        return Err(FlowError::Verification(format!(
            "stock after undo is {after}, expected {expected_before}"
        )));
    }

    let change = Change {
        field: "stock".into(),
        before: (expected_before - qty).to_string(),
        after: expected_before.to_string(),
    };
    receipt.events.push(Event {
        id: new_id("evt"),
        name: "inventory.adjustment_undone".into(),
        at: now,
        actor: input.actor.clone(),
        subject: product_id.to_string(),
        payload: EventPayload {
            id: movement.id.clone(),
            changed_fields: vec!["stock".into()],
        },
        receipt_id: receipt.id.clone(),
    });
    receipt.rolled_back = true;
    receipt.rolled_back_at = Some(now);
    receipt.changes.push(change);

    if let Err(e) = store.save_receipt(receipt).await {
        let _ = products
            .adjust_stock(
                product_id,
                kind.inverse(),
                -qty,
                "compensation: undo save failed",
            )
            .await;
        return Err(e.into());
    }

    let audit = AuditEntry {
        id: new_id("audit"),
        at: now,
        actor: input.actor.clone(),
        op_name: "inventory.undo".into(),
        idempotency_key: receipt.idempotency_key.clone(),
        reason: input.reason.clone(),
        receipt_id: receipt.id.clone(),
        undo: receipt.undo.clone(),
    };
    store.append_audit(&audit).await?;

    Ok(receipt.clone())
}

/// Enqueue a harness task (C16/C20/C21). The tracker mirror (`br`) is
/// best-effort: a missing binary leaves `br_id = None` without blocking.
pub async fn submit_task(
    store: &dyn HarnessStore,
    tracker: &dyn TaskTracker,
    clock: &dyn Clock,
    req: TaskRequest,
) -> Result<Task, FlowError> {
    require("title", &req.title)?;
    let now = clock.now();
    let facts = TaskFacts {
        requires_decision: req.requires_approval,
        ..TaskFacts::default()
    };
    let state = compute_task_state(&facts);
    let split_warning = budget_warning(req.kind, req.estimated_secs);

    let br_id = match tracker.track(req.title.trim()).await {
        Ok(id) => {
            let _ = tracker.update(&id, state).await;
            Some(id)
        }
        Err(_) => None,
    };

    let task = Task {
        id: new_id("task"),
        title: req.title.trim().to_string(),
        kind: req.kind,
        state,
        estimated_secs: req.estimated_secs,
        split_warning,
        br_id,
        facts,
        created_at: now,
        updated_at: now,
    };
    store.save_task(&task).await?;
    Ok(task)
}

/// Record new facts on a task and recompute its state deterministically (C20).
pub async fn update_task_facts(
    store: &dyn HarnessStore,
    tracker: &dyn TaskTracker,
    clock: &dyn Clock,
    task_id: &str,
    facts: TaskFacts,
) -> Result<Task, FlowError> {
    let mut task = store.get_task(task_id).await?;
    let state = compute_task_state(&facts);
    let prev = task.state;
    task.facts = facts;
    task.state = state;
    task.updated_at = clock.now();
    if prev != state {
        if let Some(br_id) = &task.br_id {
            let _ = tracker.update(br_id, state).await;
        }
    }
    store.save_task(&task).await?;
    Ok(task)
}

pub async fn list_tasks(store: &dyn HarnessStore) -> Result<Vec<Task>, FlowError> {
    Ok(store.list_tasks().await?)
}

pub async fn get_task(store: &dyn HarnessStore, id: &str) -> Result<Task, FlowError> {
    Ok(store.get_task(id).await?)
}

/// Compatibility export for callers that only need the state name.
pub fn state_label(state: TaskState) -> &'static str {
    match state {
        TaskState::Working => "working",
        TaskState::Checking => "checking",
        TaskState::Ready => "ready",
        TaskState::NeedsDecision => "needs-decision",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{NewProduct, Product};
    use crate::gate::memory::{MemoryHarnessStore, MemoryTaskTracker};
    use crate::gate::{RepoError, SystemClock};
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeRepo {
        products: Mutex<Vec<Product>>,
        movements: Mutex<Vec<crate::core::StockMovement>>,
    }

    fn product(id: &str, stock: i32) -> Product {
        let now = Utc::now();
        Product {
            id: id.into(),
            sku: id.into(),
            name: "Widget".into(),
            price_cents: 1000,
            stock,
            min_stock: 0,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        }
    }

    impl FakeRepo {
        fn with(products: Vec<Product>) -> Self {
            Self {
                products: Mutex::new(products),
                movements: Mutex::new(vec![]),
            }
        }
        fn movement_count(&self) -> usize {
            self.movements.lock().unwrap().len()
        }
        fn stock(&self, id: &str) -> i32 {
            self.products
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .stock
        }
    }

    #[async_trait]
    impl ProductRepo for FakeRepo {
        async fn create(&self, _p: NewProduct) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn list(&self) -> Result<Vec<Product>, RepoError> {
            Ok(self.products.lock().unwrap().clone())
        }
        async fn get(&self, id: &str) -> Result<Product, RepoError> {
            self.products
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id == id)
                .cloned()
                .ok_or_else(|| RepoError::NotFound(id.into()))
        }
        async fn update(&self, _id: &str, _patch: NewProduct) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn delete(&self, _id: &str) -> Result<(), RepoError> {
            unimplemented!()
        }
        async fn adjust_stock(
            &self,
            product_id: &str,
            kind: MovementKind,
            qty: i32,
            reason: &str,
        ) -> Result<(Product, crate::core::StockMovement), RepoError> {
            let updated = {
                let mut list = self.products.lock().unwrap();
                let p = list
                    .iter_mut()
                    .find(|p| p.id == product_id)
                    .ok_or_else(|| RepoError::NotFound(product_id.into()))?;
                p.stock += qty;
                p.clone()
            };
            let m = crate::core::StockMovement {
                id: format!("mv-{}", self.movement_count() + 1),
                product_id: product_id.into(),
                kind,
                qty,
                reason: reason.into(),
                at: Utc::now(),
            };
            self.movements.lock().unwrap().push(m.clone());
            Ok((updated, m))
        }
    }

    fn input(key: &str, kind: MovementKind, qty: i32) -> AdjustStockInput {
        AdjustStockInput {
            idempotency_key: key.into(),
            actor: "ana".into(),
            task_id: None,
            product_id: "A1".into(),
            kind,
            qty,
            reason: "receive".into(),
            dry_run: false,
        }
    }

    #[tokio::test]
    async fn dry_run_returns_receipt_and_writes_nothing() {
        let repo = FakeRepo::with(vec![product("A1", 10)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let mut req = input("k-dry", MovementKind::In, 5);
        req.dry_run = true;

        let receipt = apply_stock_adjustment(&repo, &store, &clock, req)
            .await
            .unwrap();

        assert!(receipt.dry_run);
        assert_eq!(receipt.changes[0].before, "10");
        assert_eq!(receipt.changes[0].after, "15");
        assert_eq!(repo.stock("A1"), 10, "stock untouched");
        assert_eq!(repo.movement_count(), 0, "no movement");
        assert!(store.receipt_by_id(&receipt.id).await.unwrap().is_none());
        assert!(store.list_audits().await.unwrap().is_empty());
        assert!(store.get_lease("product:A1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn apply_is_idempotent_and_records_evidence() {
        let repo = FakeRepo::with(vec![product("A1", 10)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;

        let first = apply_stock_adjustment(&repo, &store, &clock, input("k1", MovementKind::In, 5))
            .await
            .unwrap();
        let replay =
            apply_stock_adjustment(&repo, &store, &clock, input("k1", MovementKind::In, 5))
                .await
                .unwrap();

        assert_eq!(first.id, replay.id);
        assert_eq!(repo.stock("A1"), 15, "applied exactly once");
        assert_eq!(repo.movement_count(), 1);
        assert_eq!(first.changes[0].before, "10");
        assert_eq!(first.changes[0].after, "15");
        assert_eq!(first.events.len(), 1);
        assert_eq!(first.events[0].name, "inventory.stock_adjusted");
        assert_eq!(first.events[0].receipt_id, first.id);
        assert_eq!(
            first.undo.action,
            UndoAction::AdjustStock {
                product_id: "A1".into(),
                kind: MovementKind::Out,
                qty: -5
            }
        );
        let audits = store.list_audits().await.unwrap();
        assert_eq!(audits.len(), 1);
        assert_eq!(audits[0].receipt_id, first.id);
        assert!(
            store.get_lease("product:A1").await.unwrap().is_none(),
            "lease released after apply"
        );
    }

    #[tokio::test]
    async fn conflicting_lease_blocks_with_conflict_and_no_write() {
        let repo = FakeRepo::with(vec![product("A1", 10)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        store
            .acquire_lease("product:A1", "other-holder", None, Utc::now(), 60)
            .await
            .unwrap()
            .unwrap();

        let err = apply_stock_adjustment(&repo, &store, &clock, input("k2", MovementKind::In, 5))
            .await
            .unwrap_err();

        assert!(matches!(err, FlowError::Conflict(_)), "got {err:?}");
        assert_eq!(repo.stock("A1"), 10);
        assert_eq!(repo.movement_count(), 0);
        assert!(store.receipt_by_key("k2").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn rejects_invalid_input_and_negative_stock_without_writing() {
        let repo = FakeRepo::with(vec![product("A1", 3)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;

        let err = apply_stock_adjustment(&repo, &store, &clock, input("", MovementKind::In, 5))
            .await
            .unwrap_err();
        assert!(matches!(err, FlowError::Invalid { .. }));

        let err =
            apply_stock_adjustment(&repo, &store, &clock, input("k3", MovementKind::Out, -10))
                .await
                .unwrap_err();
        assert!(matches!(
            err,
            FlowError::Domain(crate::core::DomainError::NegativeStock)
        ));
        assert_eq!(repo.stock("A1"), 3);
        assert_eq!(repo.movement_count(), 0);
    }

    #[tokio::test]
    async fn undo_restores_stock_and_is_idempotent() {
        let repo = FakeRepo::with(vec![product("A1", 10)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;

        let receipt =
            apply_stock_adjustment(&repo, &store, &clock, input("k4", MovementKind::In, 5))
                .await
                .unwrap();
        let undo_input = UndoInput {
            actor: "luis".into(),
            reason: "wrong count".into(),
        };

        let undone = undo_receipt(&repo, &store, &clock, &receipt.id, undo_input.clone())
            .await
            .unwrap();
        assert!(undone.rolled_back);
        assert!(undone.rolled_back_at.is_some());
        assert_eq!(repo.stock("A1"), 10, "verifiable rollback");
        assert_eq!(repo.movement_count(), 2, "inverse movement written");
        assert_eq!(undone.events.len(), 2);
        assert_eq!(undone.events[1].name, "inventory.adjustment_undone");

        let again = undo_receipt(&repo, &store, &clock, &receipt.id, undo_input)
            .await
            .unwrap();
        assert_eq!(again.rolled_back_at, undone.rolled_back_at);
        assert_eq!(repo.movement_count(), 2, "undo is idempotent");
        assert_eq!(repo.stock("A1"), 10);

        let audits = store.list_audits().await.unwrap();
        assert_eq!(audits.len(), 2);
        assert_eq!(audits[1].op_name, "inventory.undo");
    }

    #[tokio::test]
    async fn failing_receipt_save_compensates_the_stock_write() {
        struct FailSave(MemoryHarnessStore);
        #[async_trait]
        impl HarnessStore for FailSave {
            async fn receipt_by_key(&self, key: &str) -> Result<Option<Receipt>, RepoError> {
                self.0.receipt_by_key(key).await
            }
            async fn receipt_by_id(&self, id: &str) -> Result<Option<Receipt>, RepoError> {
                self.0.receipt_by_id(id).await
            }
            async fn save_receipt(&self, _r: &Receipt) -> Result<(), RepoError> {
                Err(RepoError::Backend("disk full".into()))
            }
            async fn append_audit(&self, e: &AuditEntry) -> Result<(), RepoError> {
                self.0.append_audit(e).await
            }
            async fn list_audits(&self) -> Result<Vec<AuditEntry>, RepoError> {
                self.0.list_audits().await
            }
            async fn save_task(&self, t: &Task) -> Result<(), RepoError> {
                self.0.save_task(t).await
            }
            async fn list_tasks(&self) -> Result<Vec<Task>, RepoError> {
                self.0.list_tasks().await
            }
            async fn get_task(&self, id: &str) -> Result<Task, RepoError> {
                self.0.get_task(id).await
            }
            async fn save_package(
                &self,
                p: &crate::core::DecisionPackage,
            ) -> Result<(), RepoError> {
                self.0.save_package(p).await
            }
            async fn get_package(
                &self,
                id: &str,
            ) -> Result<Option<crate::core::DecisionPackage>, RepoError> {
                self.0.get_package(id).await
            }
            async fn list_packages(&self) -> Result<Vec<crate::core::DecisionPackage>, RepoError> {
                self.0.list_packages().await
            }
            async fn append_decision(
                &self,
                e: &crate::core::DecisionMemoryEntry,
            ) -> Result<(), RepoError> {
                self.0.append_decision(e).await
            }
            async fn list_decisions(
                &self,
            ) -> Result<Vec<crate::core::DecisionMemoryEntry>, RepoError> {
                self.0.list_decisions().await
            }
            async fn acquire_lease(
                &self,
                resource: &str,
                holder: &str,
                task_id: Option<&str>,
                now: DateTime<Utc>,
                ttl_secs: i64,
            ) -> Result<Option<crate::core::Lease>, RepoError> {
                self.0
                    .acquire_lease(resource, holder, task_id, now, ttl_secs)
                    .await
            }
            async fn release_lease(&self, resource: &str, holder: &str) -> Result<(), RepoError> {
                self.0.release_lease(resource, holder).await
            }
            async fn get_lease(
                &self,
                resource: &str,
            ) -> Result<Option<crate::core::Lease>, RepoError> {
                self.0.get_lease(resource).await
            }
        }

        let repo = FakeRepo::with(vec![product("A1", 10)]);
        let store = FailSave(MemoryHarnessStore::default());
        let clock = SystemClock;

        let err = apply_stock_adjustment(&repo, &store, &clock, input("k5", MovementKind::In, 5))
            .await
            .unwrap_err();
        assert!(matches!(err, FlowError::Repo(_)), "got {err:?}");
        assert_eq!(repo.stock("A1"), 10, "compensated back to before");
        assert_eq!(repo.movement_count(), 2, "apply + compensating movement");
        assert!(store.receipt_by_key("k5").await.unwrap().is_none());
        assert!(store.get_lease("product:A1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn undo_of_out_movement_uses_inverse_in_movement() {
        let repo = FakeRepo::with(vec![product("A1", 10)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let receipt =
            apply_stock_adjustment(&repo, &store, &clock, input("k6", MovementKind::Out, -4))
                .await
                .unwrap();
        assert_eq!(repo.stock("A1"), 6);
        assert_eq!(
            receipt.undo.action,
            UndoAction::AdjustStock {
                product_id: "A1".into(),
                kind: MovementKind::In,
                qty: 4
            }
        );
        undo_receipt(
            &repo,
            &store,
            &clock,
            &receipt.id,
            UndoInput {
                actor: "ana".into(),
                reason: "mistake".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(repo.stock("A1"), 10);
    }

    #[tokio::test]
    async fn submit_task_sets_deterministic_state_and_budget_warning() {
        let store = MemoryHarnessStore::default();
        let tracker = MemoryTaskTracker::default();
        let clock = SystemClock;

        let plain = submit_task(
            &store,
            &tracker,
            &clock,
            TaskRequest {
                title: "Ajustar stock".into(),
                kind: crate::core::TaskKind::Simple,
                estimated_secs: 4,
                requires_approval: false,
            },
        )
        .await
        .unwrap();
        assert_eq!(plain.state, TaskState::Working);
        assert!(plain.split_warning.is_none());
        assert_eq!(plain.br_id.as_deref(), Some("mem-1"));

        let risky = submit_task(
            &store,
            &tracker,
            &clock,
            TaskRequest {
                title: "Borrar todo".into(),
                kind: crate::core::TaskKind::Planned,
                estimated_secs: 4000,
                requires_approval: true,
            },
        )
        .await
        .unwrap();
        assert_eq!(risky.state, TaskState::NeedsDecision);
        assert!(risky.split_warning.as_deref().unwrap().contains("1800"));

        let ready = update_task_facts(
            &store,
            &tracker,
            &clock,
            &plain.id,
            TaskFacts {
                has_plan: true,
                applied: true,
                verified: true,
                checks_passed: true,
                requires_decision: false,
            },
        )
        .await
        .unwrap();
        assert_eq!(ready.state, TaskState::Ready);
        assert_eq!(store.list_tasks().await.unwrap().len(), 2);
        assert!(tracker
            .updates()
            .iter()
            .any(|(id, s)| id == &plain.br_id.clone().unwrap() && *s == TaskState::Ready));
    }

    #[tokio::test]
    async fn tracker_failure_does_not_block_task_submission() {
        struct DownTracker;
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        #[async_trait]
        impl TaskTracker for DownTracker {
            async fn track(&self, _title: &str) -> Result<String, RepoError> {
                CALLS.fetch_add(1, Ordering::Relaxed);
                Err(RepoError::Backend("br missing".into()))
            }
            async fn update(&self, _id: &str, _state: TaskState) -> Result<(), RepoError> {
                Ok(())
            }
        }
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let task = submit_task(
            &store,
            &DownTracker,
            &clock,
            TaskRequest {
                title: "t".into(),
                kind: crate::core::TaskKind::Simple,
                estimated_secs: 1,
                requires_approval: false,
            },
        )
        .await
        .unwrap();
        assert!(task.br_id.is_none());
        assert_eq!(task.state, TaskState::Working);
        assert_eq!(CALLS.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn empty_task_title_is_invalid() {
        let store = MemoryHarnessStore::default();
        let tracker = MemoryTaskTracker::default();
        let clock = SystemClock;
        let err = submit_task(
            &store,
            &tracker,
            &clock,
            TaskRequest {
                title: "  ".into(),
                kind: crate::core::TaskKind::Simple,
                estimated_secs: 1,
                requires_approval: false,
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, FlowError::Invalid { field: "title", .. }));
        assert!(store.list_tasks().await.unwrap().is_empty());
    }
}
