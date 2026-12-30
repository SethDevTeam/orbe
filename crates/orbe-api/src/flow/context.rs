//! App context capture (D14): the orbe's app-native "eyes".
//!
//! Builds a frozen snapshot from native app state only — route, visible
//! entities (inventory products), selection, open form (sensitive fields
//! redacted), recent events/tasks and optional DOM/a11y subset. Visual capture
//! is only returned when explicitly consented; the snapshot always carries a
//! privacy line and fits a byte budget. Never touches OS capture.

use super::inventory::FlowError;
use crate::core::{
    new_id, privacy_line, redact_form, trim_to_budget, validate_visual_consent, AppContext,
    Consent, ContextEntity, ContextEvent, ContextSelection, ContextTask, DomNode, FormState,
    VisualCapture, CONTEXT_BUDGET_BYTES,
};
use crate::gate::{Clock, HarnessStore, ProductRepo};

const DEFAULT_ENTITY_LIMIT: usize = 20;
const DEFAULT_EVENT_LIMIT: usize = 10;
const DEFAULT_TASK_LIMIT: usize = 5;

/// Native state the UI sends when it asks the harness to look.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ContextRequest {
    pub route: String,
    /// Active product search term; scopes visible entities like the UI list.
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub entity_limit: Option<usize>,
    #[serde(default)]
    pub event_limit: Option<usize>,
    #[serde(default)]
    pub task_limit: Option<usize>,
    #[serde(default)]
    pub selection: Option<ContextSelection>,
    #[serde(default)]
    pub form: Option<FormState>,
    #[serde(default)]
    pub dom: Option<DomNode>,
    #[serde(default)]
    pub visual: Option<VisualCapture>,
    #[serde(default)]
    pub consent: Option<Consent>,
    #[serde(default)]
    pub budget_bytes: Option<usize>,
}

/// Cache scope for a request: view route + active search.
pub fn context_scope(req: &ContextRequest) -> String {
    format!(
        "{}|{}",
        req.route.trim(),
        req.search.as_deref().unwrap_or("").trim().to_lowercase()
    )
}

/// Capture the app context snapshot (D14).
///
/// * `consent.app_context = false` → `Invalid` (nothing is read).
/// * `visual` without `consent.visual_capture` → `Invalid` (never silent).
/// * Sensitive form fields are redacted; the snapshot is trimmed to budget.
pub async fn capture_context(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    req: ContextRequest,
) -> Result<AppContext, FlowError> {
    if req.route.trim().is_empty() {
        return Err(FlowError::Invalid {
            field: "route",
            reason: "must not be empty".into(),
        });
    }
    let consent = req.consent.unwrap_or_default();
    if !consent.app_context {
        return Err(FlowError::Invalid {
            field: "consent",
            reason: "reading app context is disabled".into(),
        });
    }
    validate_visual_consent(&req.visual, &consent).map_err(|reason| FlowError::Invalid {
        field: "visual_capture",
        reason: reason.into(),
    })?;

    let now = clock.now();

    // Visible entities mirror the inventory list/search.
    let entity_limit = req.entity_limit.unwrap_or(DEFAULT_ENTITY_LIMIT);
    let mut products_list = match req.search.as_deref() {
        Some(q) if !q.trim().is_empty() => super::inventory::search_products(products, q).await?,
        _ => super::inventory::list_products(products).await?,
    };
    products_list.truncate(entity_limit);
    let visible_entities = products_list
        .into_iter()
        .map(|p| ContextEntity {
            kind: "product".into(),
            id: p.id,
            label: p.name,
            summary: format!("sku={} stock={} min={}", p.sku, p.stock, p.min_stock),
        })
        .collect::<Vec<_>>();

    // Recent events come from the harness audit trail, newest first.
    let event_limit = req.event_limit.unwrap_or(DEFAULT_EVENT_LIMIT);
    let mut audits = store.list_audits().await?;
    audits.reverse();
    audits.truncate(event_limit);
    let recent_events = audits
        .into_iter()
        .map(|a| ContextEvent {
            name: a.op_name,
            at: a.at,
            actor: a.actor,
            subject: a.receipt_id,
        })
        .collect();

    // Recent tasks, newest first.
    let task_limit = req.task_limit.unwrap_or(DEFAULT_TASK_LIMIT);
    let mut tasks = store.list_tasks().await?;
    tasks.sort_by_key(|t| std::cmp::Reverse(t.created_at));
    tasks.truncate(task_limit);
    let recent_tasks = tasks
        .into_iter()
        .map(|t| ContextTask {
            id: t.id,
            title: t.title,
            state: super::assistant::state_label(t.state).to_string(),
        })
        .collect();

    // Redact sensitive form values before they enter the snapshot.
    let mut redacted_fields = Vec::new();
    let form = req.form.map(|mut f| {
        redacted_fields = redact_form(&mut f);
        f
    });

    let budget = req.budget_bytes.unwrap_or(CONTEXT_BUDGET_BYTES);
    let mut ctx = AppContext {
        id: new_id("ctx"),
        captured_at: now,
        route: req.route.trim().to_string(),
        visible_entities,
        selection: req.selection,
        form,
        recent_events,
        recent_tasks,
        dom: req.dom,
        visual: req.visual,
        redacted_fields,
        consent,
        budget_bytes: budget,
        bytes_used: 0,
        truncated: Vec::new(),
        privacy_line: String::new(),
    };

    let mut trimmed = trim_to_budget(&mut ctx, budget);
    // Re-trim once if the final privacy line pushes the JSON over budget.
    let line = privacy_line(
        ctx.visible_entities.len(),
        ctx.recent_events.len(),
        ctx.recent_tasks.len(),
        ctx.redacted_fields.len(),
        ctx.visual.is_some(),
    );
    ctx.privacy_line = line;
    if serialized_len(&ctx) > budget {
        let more = trim_to_budget(&mut ctx, budget);
        for s in more {
            if !trimmed.contains(&s) {
                trimmed.push(s);
            }
        }
        ctx.privacy_line = privacy_line(
            ctx.visible_entities.len(),
            ctx.recent_events.len(),
            ctx.recent_tasks.len(),
            ctx.redacted_fields.len(),
            ctx.visual.is_some(),
        );
    }
    ctx.bytes_used = serialized_len(&ctx);
    ctx.truncated = trimmed;
    Ok(ctx)
}

fn serialized_len(ctx: &AppContext) -> usize {
    serde_json::to_string(ctx).map(|s| s.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{
        new_id, AuditEntry, MovementKind, NewProduct, Product, Task, TaskFacts, TaskKind,
        TaskState, UndoAction, UndoHandle,
    };
    use crate::gate::memory::MemoryHarnessStore;
    use crate::gate::{RepoError, SystemClock};
    use async_trait::async_trait;

    struct FakeProducts(Vec<Product>);

    fn product(id: &str, stock: i32) -> Product {
        let now = chrono::Utc::now();
        Product {
            id: id.into(),
            sku: id.into(),
            name: format!("Producto {id}"),
            price_cents: 100,
            stock,
            min_stock: 1,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[async_trait]
    impl ProductRepo for FakeProducts {
        async fn create(&self, _p: NewProduct) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn list(&self) -> Result<Vec<Product>, RepoError> {
            Ok(self.0.clone())
        }
        async fn get(&self, id: &str) -> Result<Product, RepoError> {
            self.0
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
            _id: &str,
            _k: MovementKind,
            _q: i32,
            _r: &str,
        ) -> Result<(Product, crate::core::StockMovement), RepoError> {
            unimplemented!()
        }
    }

    fn audit(receipt: &str) -> AuditEntry {
        AuditEntry {
            id: new_id("audit"),
            at: chrono::Utc::now(),
            actor: "ana".into(),
            op_name: "inventory.adjust_stock".into(),
            idempotency_key: "k".into(),
            reason: "receive".into(),
            receipt_id: receipt.into(),
            undo: UndoHandle {
                receipt_id: receipt.into(),
                action: UndoAction::AdjustStock {
                    product_id: "A1".into(),
                    kind: MovementKind::Out,
                    qty: -1,
                },
            },
        }
    }

    fn task(title: &str) -> Task {
        let now = chrono::Utc::now();
        Task {
            id: new_id("task"),
            title: title.into(),
            kind: TaskKind::Simple,
            state: TaskState::Working,
            estimated_secs: 1,
            split_warning: None,
            br_id: None,
            facts: TaskFacts::default(),
            created_at: now,
            updated_at: now,
        }
    }

    fn req() -> ContextRequest {
        ContextRequest {
            route: "/inventory".into(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn snapshot_has_route_entities_events_tasks_privacy_line() {
        let products = FakeProducts(vec![product("A1", 3), product("B2", 8)]);
        let store = MemoryHarnessStore::default();
        store.append_audit(&audit("r1")).await.unwrap();
        store.save_task(&task("Reponer")).await.unwrap();
        let clock = SystemClock;

        let ctx = capture_context(&products, &store, &clock, req())
            .await
            .unwrap();

        assert!(ctx.id.starts_with("ctx-"));
        assert_eq!(ctx.route, "/inventory");
        assert_eq!(ctx.visible_entities.len(), 2);
        assert!(ctx.visible_entities[0].summary.contains("stock=3"));
        assert_eq!(ctx.recent_events.len(), 1);
        assert_eq!(ctx.recent_events[0].subject, "r1");
        assert_eq!(ctx.recent_tasks.len(), 1);
        assert_eq!(ctx.recent_tasks[0].state, "working");
        assert!(ctx.privacy_line.contains("2 entidades"));
        assert!(ctx.privacy_line.contains("captura visual: no"));
        assert!(ctx.visual.is_none());
        assert!(ctx.bytes_used <= CONTEXT_BUDGET_BYTES);
    }

    #[tokio::test]
    async fn search_scopes_visible_entities() {
        let products = FakeProducts(vec![product("A1", 3), product("B2", 8)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let mut r = req();
        r.search = Some("b2".into());
        let ctx = capture_context(&products, &store, &clock, r).await.unwrap();
        assert_eq!(ctx.visible_entities.len(), 1);
        assert_eq!(ctx.visible_entities[0].id, "B2");
    }

    #[tokio::test]
    async fn redacts_sensitive_form_fields_in_snapshot() {
        let products = FakeProducts(vec![]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let mut r = req();
        r.form = Some(FormState {
            name: "login".into(),
            fields: vec![
                crate::core::FormField {
                    name: "name".into(),
                    value: "Arroz".into(),
                },
                crate::core::FormField {
                    name: "password".into(),
                    value: "hunter2".into(),
                },
            ],
        });
        let ctx = capture_context(&products, &store, &clock, r).await.unwrap();
        assert_eq!(ctx.redacted_fields, vec!["password"]);
        assert_eq!(ctx.form.unwrap().fields[1].value, "[redacted]");
        assert!(ctx.privacy_line.contains("1 campos sensibles redactados"));
    }

    #[tokio::test]
    async fn visual_capture_requires_consent_and_is_returned_when_granted() {
        let products = FakeProducts(vec![]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;

        let mut denied = req();
        denied.visual = Some(VisualCapture { note: None });
        let err = capture_context(&products, &store, &clock, denied)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            FlowError::Invalid {
                field: "visual_capture",
                ..
            }
        ));

        let mut allowed = req();
        allowed.visual = Some(VisualCapture { note: None });
        allowed.consent = Some(Consent {
            app_context: true,
            visual_capture: true,
        });
        let ctx = capture_context(&products, &store, &clock, allowed)
            .await
            .unwrap();
        assert!(ctx.visual.is_some());
        assert!(ctx.privacy_line.contains("solicitada con permiso"));
    }

    #[tokio::test]
    async fn disabled_consent_reads_nothing() {
        let products = FakeProducts(vec![product("A1", 3)]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let mut r = req();
        r.consent = Some(Consent {
            app_context: false,
            visual_capture: false,
        });
        let err = capture_context(&products, &store, &clock, r)
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            FlowError::Invalid {
                field: "consent",
                ..
            }
        ));
    }

    #[tokio::test]
    async fn snapshot_is_trimmed_to_budget() {
        let products = FakeProducts((0..30).map(|i| product(&format!("P{i}"), 1)).collect());
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let mut r = req();
        r.dom = Some(DomNode {
            role: "main".into(),
            name: Some("Inventario".into()),
            children: vec![],
        });
        r.budget_bytes = Some(900);
        let ctx = capture_context(&products, &store, &clock, r).await.unwrap();
        assert!(ctx.truncated.contains(&"dom".to_string()));
        assert!(
            ctx.bytes_used <= 900,
            "bytes_used={} {:?}",
            ctx.bytes_used,
            ctx.truncated
        );
        assert!(ctx.visible_entities.len() < 20);
    }

    #[tokio::test]
    async fn empty_route_is_invalid() {
        let products = FakeProducts(vec![]);
        let store = MemoryHarnessStore::default();
        let clock = SystemClock;
        let err = capture_context(&products, &store, &clock, ContextRequest::default())
            .await
            .unwrap_err();
        assert!(matches!(err, FlowError::Invalid { field: "route", .. }));
    }
}
