//! Assistant harness REST handlers (`/api/v1/assistant/*`).
//!
//! V1: imports `crate::flow` + `crate::core` only; error mapping is reused from
//! `wire::inventory::ApiError` (409 conflict/lease, 422 invalid, 404 not found).

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};

use crate::core::{
    AdjustStockInput, AppContext, AuditEntry, DecisionMemoryEntry, DecisionPackage,
    DecisionRequest, DetectOptions, NewDecisionPackage, Proposal, Receipt, ResolveDecision, Task,
    TaskFacts, TaskRequest, UndoInput,
};
use crate::flow::{self, context::ContextRequest, DecisionOutcome, HomeView};
use crate::gate::{Runtime, SystemClock};
use crate::wire::inventory::ApiError;

#[derive(Clone)]
pub struct AssistantState {
    pub runtime: Runtime,
}

pub fn router(state: AssistantState) -> Router {
    Router::new()
        .route("/tasks", get(list_tasks).post(submit_task))
        .route("/tasks/{id}", get(get_task))
        .route("/tasks/{id}/facts", post(update_task_facts))
        .route("/stock-adjustments", post(apply_adjustment))
        .route("/receipts/{id}", get(get_receipt))
        .route("/receipts/{id}/undo", post(undo))
        .route("/audits", get(list_audits))
        .route("/context", post(capture_context))
        .route("/decisions", post(decide))
        .route("/dirty-data", get(dirty_data))
        .route("/home", get(home))
        .route("/packages", post(create_package))
        .route("/packages/{id}/resolve", post(resolve_package))
        .with_state(state)
}

async fn list_tasks(State(s): State<AssistantState>) -> Result<Json<Vec<Task>>, ApiError> {
    Ok(Json(flow::list_tasks(s.runtime.harness.as_ref()).await?))
}

async fn submit_task(
    State(s): State<AssistantState>,
    Json(req): Json<TaskRequest>,
) -> Result<Json<Task>, ApiError> {
    let clock = SystemClock;
    let task = flow::submit_task(
        s.runtime.harness.as_ref(),
        s.runtime.tracker.as_ref(),
        &clock,
        req,
    )
    .await?;
    s.runtime.invalidate_context();
    Ok(Json(task))
}

async fn get_task(
    State(s): State<AssistantState>,
    Path(id): Path<String>,
) -> Result<Json<Task>, ApiError> {
    Ok(Json(flow::get_task(s.runtime.harness.as_ref(), &id).await?))
}

async fn update_task_facts(
    State(s): State<AssistantState>,
    Path(id): Path<String>,
    Json(facts): Json<TaskFacts>,
) -> Result<Json<Task>, ApiError> {
    let clock = SystemClock;
    let task = flow::update_task_facts(
        s.runtime.harness.as_ref(),
        s.runtime.tracker.as_ref(),
        &clock,
        &id,
        facts,
    )
    .await?;
    s.runtime.invalidate_context();
    Ok(Json(task))
}

async fn apply_adjustment(
    State(s): State<AssistantState>,
    Json(input): Json<AdjustStockInput>,
) -> Result<Json<Receipt>, ApiError> {
    let clock = SystemClock;
    let receipt = flow::apply_stock_adjustment(
        s.runtime.products.as_ref(),
        s.runtime.harness.as_ref(),
        &clock,
        input,
    )
    .await?;
    s.runtime.invalidate_context();
    Ok(Json(receipt))
}

async fn get_receipt(
    State(s): State<AssistantState>,
    Path(id): Path<String>,
) -> Result<Json<Option<Receipt>>, ApiError> {
    Ok(Json(
        flow::get_receipt(s.runtime.harness.as_ref(), &id).await?,
    ))
}

async fn undo(
    State(s): State<AssistantState>,
    Path(id): Path<String>,
    Json(input): Json<UndoInput>,
) -> Result<Json<Receipt>, ApiError> {
    let clock = SystemClock;
    let receipt = flow::undo_receipt(
        s.runtime.products.as_ref(),
        s.runtime.harness.as_ref(),
        &clock,
        &id,
        input,
    )
    .await?;
    s.runtime.invalidate_context();
    Ok(Json(receipt))
}

async fn list_audits(State(s): State<AssistantState>) -> Result<Json<Vec<AuditEntry>>, ApiError> {
    Ok(Json(flow::list_audits(s.runtime.harness.as_ref()).await?))
}

/// D14: frozen app-context snapshot, served from the short-lived cache when
/// fresh for the same view scope.
async fn capture_context(
    State(s): State<AssistantState>,
    Json(req): Json<ContextRequest>,
) -> Result<Json<AppContext>, ApiError> {
    let clock = SystemClock;
    let scope = flow::context_scope(&req);
    // Cache only plain page snapshots: consent, form, selection, DOM and visual
    // requests must be evaluated per call (never reuse another request's data).
    let cacheable = req.visual.is_none()
        && req.form.is_none()
        && req.selection.is_none()
        && req.dom.is_none()
        && req.consent.map(|c| c.app_context).unwrap_or(true)
        && !req.route.trim().is_empty();
    if cacheable {
        if let Some(cached) = s.runtime.cached_context(&scope, chrono::Utc::now()) {
            return Ok(Json(cached));
        }
    }
    let ctx = flow::capture_context(
        s.runtime.products.as_ref(),
        s.runtime.harness.as_ref(),
        &clock,
        req,
    )
    .await?;
    if cacheable {
        s.runtime.store_context(&scope, ctx.clone());
    }
    Ok(Json(ctx))
}

/// D15: typed questions → calibrated answers routed by threshold, with the
/// rules floor as automatic fallback.
async fn decide(
    State(s): State<AssistantState>,
    Json(req): Json<DecisionRequest>,
) -> Result<Json<DecisionOutcome>, ApiError> {
    let out = flow::decide(
        s.runtime.decision.as_ref(),
        s.runtime.decision_fallback.as_ref(),
        None,
        req,
    )
    .await?;
    Ok(Json(out))
}

/// D16: dirty-data proposals (read-only; never auto-corrected, V14).
async fn dirty_data(State(s): State<AssistantState>) -> Result<Json<Vec<Proposal>>, ApiError> {
    Ok(Json(
        flow::detect_dirty_data(s.runtime.products.as_ref(), DetectOptions::default()).await?,
    ))
}

/// T45: mission-control home (attention + packages + decision memory).
async fn home(State(s): State<AssistantState>) -> Result<Json<HomeView>, ApiError> {
    Ok(Json(
        flow::build_home(
            s.runtime.products.as_ref(),
            s.runtime.harness.as_ref(),
            DetectOptions::default(),
        )
        .await?,
    ))
}

async fn create_package(
    State(s): State<AssistantState>,
    Json(req): Json<NewDecisionPackage>,
) -> Result<Json<DecisionPackage>, ApiError> {
    let clock = SystemClock;
    Ok(Json(
        flow::create_package(s.runtime.harness.as_ref(), &clock, req).await?,
    ))
}

async fn resolve_package(
    State(s): State<AssistantState>,
    Path(id): Path<String>,
    Json(req): Json<ResolveDecision>,
) -> Result<Json<(DecisionPackage, DecisionMemoryEntry)>, ApiError> {
    let clock = SystemClock;
    let out = flow::resolve_decision_package(s.runtime.harness.as_ref(), &clock, &id, req).await?;
    s.runtime.invalidate_context();
    Ok(Json(out))
}
