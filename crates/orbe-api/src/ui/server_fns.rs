//! Dioxus `#[server]` functions.
//!
//! Sole FE→data path (V7). Each function takes the runtime by HTTP request
//! extension injected in `main.rs` via `DioxusRouterExt::serve_dioxus_application`.
//!
//! For Phase 2 we lazy-init an in-process SurrealDB handle on the server side
//! (via `tokio::sync::OnceCell`) so server fns can be called concurrently.
//! Phase 3 should switch to a request-scoped runtime passed via Axum `State`.

use dioxus::prelude::*;

use crate::core::{
    AdjustStockInput, AppContext, AuditEntry, Category, DecisionMemoryEntry, DecisionPackage,
    DecisionRequest, DetectOptions, HelpPrompt, MovementKind, NewCategory, NewDecisionPackage,
    NewProduct, NewSupplier, Product, Proposal, Receipt, ResolveDecision, StockMovement, Supplier,
    Task, TaskFacts, TaskRequest, UndoInput,
};
use crate::flow::context::ContextRequest;
use crate::flow::help::HelpSuggestRequest;
use crate::flow::{self, DecisionOutcome, FlowError, HomeView};
use crate::gate::{CategoryRepo, MovementLog, SupplierRepo};

#[cfg(feature = "server")]
use crate::gate::Runtime;

#[cfg(feature = "server")]
static RUNTIME: tokio::sync::OnceCell<Runtime> = tokio::sync::OnceCell::const_new();

/// Share the process-wide runtime with the server fns so the UI and the REST
/// API (and CLI) operate on the SAME store instead of two divergent DBs.
#[cfg(feature = "server")]
pub fn init_runtime(rt: Runtime) {
    let _ = RUNTIME.set(rt);
}

#[cfg(feature = "server")]
async fn runtime() -> Result<&'static Runtime, ServerFnError> {
    RUNTIME
        .get_or_try_init(|| async {
            Runtime::boot()
                .await
                .map_err(|e| ServerFnError::new(e.to_string()))
        })
        .await
}

fn map_err(e: FlowError) -> ServerFnError {
    ServerFnError::new(e.to_string())
}

// Each #[get/#[post]] here generates a server endpoint AND a client-side
// free function with the same name. Components call the free function
// directly (it returns Result<_, ServerFnError> and dispatches via fetch).

// Query param (`?q`), not body: the browser cannot send a body on GET, and a
// body struct with `q: None` would still serialize to `{"q":null}`.
#[get("/api/products?q")]
pub async fn list_products(q: Option<String>) -> Result<Vec<Product>, ServerFnError> {
    let rt = runtime().await?;
    match q.as_deref() {
        Some(term) if !term.trim().is_empty() => flow::search_products(rt.products.as_ref(), term)
            .await
            .map_err(map_err),
        _ => flow::list_products(rt.products.as_ref())
            .await
            .map_err(map_err),
    }
}

#[get("/api/products/images")]
pub async fn list_image_ids() -> Result<Vec<String>, ServerFnError> {
    let rt = runtime().await?;
    flow::list_image_ids(rt.images.as_ref())
        .await
        .map_err(map_err)
}

#[get("/api/products/{id}")]
pub async fn get_product(id: String) -> Result<Product, ServerFnError> {
    let rt = runtime().await?;
    flow::get_product(rt.products.as_ref(), &id)
        .await
        .map_err(map_err)
}

#[post("/api/products")]
pub async fn create_product(new: NewProduct) -> Result<Product, ServerFnError> {
    let rt = runtime().await?;
    flow::create_product(rt.products.as_ref(), new)
        .await
        .map_err(map_err)
}

#[put("/api/products/{id}")]
pub async fn update_product(id: String, patch: NewProduct) -> Result<Product, ServerFnError> {
    let rt = runtime().await?;
    flow::update_product(rt.products.as_ref(), &id, patch)
        .await
        .map_err(map_err)
}

#[delete("/api/products/{id}")]
pub async fn delete_product(id: String) -> Result<(), ServerFnError> {
    let rt = runtime().await?;
    flow::delete_product(rt.products.as_ref(), &id)
        .await
        .map_err(map_err)
}

#[post("/api/products/{id}/stock")]
pub async fn adjust_stock(
    id: String,
    kind: MovementKind,
    qty: i32,
    reason: String,
) -> Result<(Product, StockMovement), ServerFnError> {
    let rt = runtime().await?;
    flow::adjust_stock(rt.products.as_ref(), &id, kind, qty, &reason)
        .await
        .map_err(map_err)
}

#[get("/api/products/{id}/movements")]
pub async fn list_movements(id: String) -> Result<Vec<StockMovement>, ServerFnError> {
    let rt = runtime().await?;
    MovementLog::list_for_product(rt.movements.as_ref(), &id)
        .await
        .map_err(FlowError::from)
        .map_err(map_err)
}

#[get("/api/alerts")]
pub async fn list_alerts() -> Result<Vec<Product>, ServerFnError> {
    let rt = runtime().await?;
    flow::low_stock_alerts(rt.products.as_ref())
        .await
        .map_err(map_err)
}

#[get("/api/categories")]
pub async fn list_categories() -> Result<Vec<Category>, ServerFnError> {
    let rt = runtime().await?;
    flow::list_categories(rt.categories.as_ref())
        .await
        .map_err(map_err)
}

#[get("/api/categories/{slug}")]
pub async fn get_category(slug: String) -> Result<Category, ServerFnError> {
    let rt = runtime().await?;
    CategoryRepo::get(rt.categories.as_ref(), &slug)
        .await
        .map_err(FlowError::from)
        .map_err(map_err)
}

#[post("/api/categories")]
pub async fn create_category(new: NewCategory) -> Result<Category, ServerFnError> {
    let rt = runtime().await?;
    flow::create_category(rt.categories.as_ref(), new)
        .await
        .map_err(map_err)
}

#[delete("/api/categories/{slug}")]
pub async fn delete_category(slug: String) -> Result<(), ServerFnError> {
    let rt = runtime().await?;
    flow::delete_category(rt.categories.as_ref(), &slug)
        .await
        .map_err(map_err)
}

#[get("/api/suppliers")]
pub async fn list_suppliers() -> Result<Vec<Supplier>, ServerFnError> {
    let rt = runtime().await?;
    flow::list_suppliers(rt.suppliers.as_ref())
        .await
        .map_err(map_err)
}

#[get("/api/suppliers/{id}")]
pub async fn get_supplier(id: String) -> Result<Supplier, ServerFnError> {
    let rt = runtime().await?;
    SupplierRepo::get(rt.suppliers.as_ref(), &id)
        .await
        .map_err(FlowError::from)
        .map_err(map_err)
}

#[post("/api/suppliers")]
pub async fn create_supplier(new: NewSupplier) -> Result<Supplier, ServerFnError> {
    let rt = runtime().await?;
    flow::create_supplier(rt.suppliers.as_ref(), new)
        .await
        .map_err(map_err)
}

#[delete("/api/suppliers/{id}")]
pub async fn delete_supplier(id: String) -> Result<(), ServerFnError> {
    let rt = runtime().await?;
    flow::delete_supplier(rt.suppliers.as_ref(), &id)
        .await
        .map_err(map_err)
}

// ── Assistant harness (parity with /api/v1/assistant) ──────────────────────

#[get("/api/assistant/tasks")]
pub async fn list_tasks() -> Result<Vec<Task>, ServerFnError> {
    let rt = runtime().await?;
    flow::list_tasks(rt.harness.as_ref()).await.map_err(map_err)
}

#[post("/api/assistant/tasks")]
pub async fn submit_task(req: TaskRequest) -> Result<Task, ServerFnError> {
    let rt = runtime().await?;
    let task = flow::submit_task(
        rt.harness.as_ref(),
        rt.tracker.as_ref(),
        &crate::gate::SystemClock,
        req,
    )
    .await
    .map_err(map_err)?;
    rt.invalidate_context();
    Ok(task)
}

#[get("/api/assistant/tasks/{id}")]
pub async fn get_task(id: String) -> Result<Task, ServerFnError> {
    let rt = runtime().await?;
    flow::get_task(rt.harness.as_ref(), &id)
        .await
        .map_err(map_err)
}

#[post("/api/assistant/tasks/{id}/facts")]
pub async fn update_task_facts(id: String, facts: TaskFacts) -> Result<Task, ServerFnError> {
    let rt = runtime().await?;
    let task = flow::update_task_facts(
        rt.harness.as_ref(),
        rt.tracker.as_ref(),
        &crate::gate::SystemClock,
        &id,
        facts,
    )
    .await
    .map_err(map_err)?;
    rt.invalidate_context();
    Ok(task)
}

#[post("/api/assistant/stock-adjustments")]
pub async fn apply_stock_adjustment(input: AdjustStockInput) -> Result<Receipt, ServerFnError> {
    let rt = runtime().await?;
    let receipt = flow::apply_stock_adjustment(
        rt.products.as_ref(),
        rt.harness.as_ref(),
        &crate::gate::SystemClock,
        input,
    )
    .await
    .map_err(map_err)?;
    rt.invalidate_context();
    Ok(receipt)
}

#[get("/api/assistant/receipts/{id}")]
pub async fn get_receipt(id: String) -> Result<Option<Receipt>, ServerFnError> {
    let rt = runtime().await?;
    flow::get_receipt(rt.harness.as_ref(), &id)
        .await
        .map_err(map_err)
}

#[post("/api/assistant/receipts/{id}/undo")]
pub async fn undo_receipt(id: String, input: UndoInput) -> Result<Receipt, ServerFnError> {
    let rt = runtime().await?;
    let receipt = flow::undo_receipt(
        rt.products.as_ref(),
        rt.harness.as_ref(),
        &crate::gate::SystemClock,
        &id,
        input,
    )
    .await
    .map_err(map_err)?;
    rt.invalidate_context();
    Ok(receipt)
}

/// D14: capture the app context snapshot for the orbe (visible indicator when
/// the UI shows it; visual capture only with explicit consent).
#[post("/api/assistant/context")]
pub async fn capture_app_context(req: ContextRequest) -> Result<AppContext, ServerFnError> {
    let rt = runtime().await?;
    let clock = crate::gate::SystemClock;
    let scope = flow::context_scope(&req);
    let cacheable = req.visual.is_none()
        && req.form.is_none()
        && req.selection.is_none()
        && req.dom.is_none()
        && req.consent.map(|c| c.app_context).unwrap_or(true)
        && !req.route.trim().is_empty();
    if cacheable {
        if let Some(cached) = rt.cached_context(&scope, chrono::Utc::now()) {
            return Ok(cached);
        }
    }
    let ctx = flow::capture_context(rt.products.as_ref(), rt.harness.as_ref(), &clock, req)
        .await
        .map_err(map_err)?;
    if cacheable {
        rt.store_context(&scope, ctx.clone());
    }
    Ok(ctx)
}

#[get("/api/assistant/audits")]
pub async fn list_audits() -> Result<Vec<AuditEntry>, ServerFnError> {
    let rt = runtime().await?;
    flow::list_audits(rt.harness.as_ref())
        .await
        .map_err(map_err)
}

/// Fresh idempotency key for UI-initiated harness mutations.
#[get("/api/assistant/new-key")]
pub async fn new_idempotency_key() -> Result<String, ServerFnError> {
    Ok(crate::core::new_id("ui"))
}

#[get("/api/assistant/dirty-data")]
pub async fn dirty_data() -> Result<Vec<Proposal>, ServerFnError> {
    let rt = runtime().await?;
    flow::detect_dirty_data(rt.products.as_ref(), DetectOptions::default())
        .await
        .map_err(map_err)
}

#[get("/api/assistant/home")]
pub async fn home() -> Result<HomeView, ServerFnError> {
    let rt = runtime().await?;
    flow::build_home(
        rt.products.as_ref(),
        rt.harness.as_ref(),
        DetectOptions::default(),
    )
    .await
    .map_err(map_err)
}

#[post("/api/assistant/packages")]
pub async fn create_package(req: NewDecisionPackage) -> Result<DecisionPackage, ServerFnError> {
    let rt = runtime().await?;
    flow::create_package(rt.harness.as_ref(), &crate::gate::SystemClock, req)
        .await
        .map_err(map_err)
}

#[post("/api/assistant/packages/{id}/resolve")]
pub async fn resolve_package(
    id: String,
    req: ResolveDecision,
) -> Result<(DecisionPackage, DecisionMemoryEntry), ServerFnError> {
    let rt = runtime().await?;
    let out =
        flow::resolve_decision_package(rt.harness.as_ref(), &crate::gate::SystemClock, &id, req)
            .await
            .map_err(map_err)?;
    rt.invalidate_context();
    Ok(out)
}

#[post("/api/assistant/help")]
pub async fn suggest_help(req: HelpSuggestRequest) -> Result<Option<HelpPrompt>, ServerFnError> {
    let rt = runtime().await?;
    flow::suggest_help(
        rt.products.as_ref(),
        rt.harness.as_ref(),
        rt.decision.as_ref(),
        rt.decision_fallback.as_ref(),
        req,
    )
    .await
    .map_err(map_err)
}

#[post("/api/assistant/help/answer")]
pub async fn answer_help(
    prompt: HelpPrompt,
    choice: String,
) -> Result<DecisionMemoryEntry, ServerFnError> {
    let rt = runtime().await?;
    let entry = flow::answer_help(
        rt.harness.as_ref(),
        &crate::gate::SystemClock,
        &prompt,
        &choice,
        "ui",
    )
    .await
    .map_err(map_err)?;
    rt.invalidate_context();
    Ok(entry)
}

#[post("/api/assistant/decisions")]
pub async fn request_decision(req: DecisionRequest) -> Result<DecisionOutcome, ServerFnError> {
    let rt = runtime().await?;
    flow::decide(
        rt.decision.as_ref(),
        rt.decision_fallback.as_ref(),
        None,
        req,
    )
    .await
    .map_err(map_err)
}
