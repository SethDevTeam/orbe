//! Assistant harness REST handlers (`/api/v1/assistant/*`).
//!
//! V1: imports `crate::flow` + `crate::core` only; error mapping is reused from
//! `wire::inventory::ApiError` (409 conflict/lease, 422 invalid, 404 not found).

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};

use crate::core::{AdjustStockInput, AuditEntry, Receipt, Task, TaskFacts, TaskRequest, UndoInput};
use crate::flow;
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
    Ok(Json(
        flow::submit_task(
            s.runtime.harness.as_ref(),
            s.runtime.tracker.as_ref(),
            &clock,
            req,
        )
        .await?,
    ))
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
    Ok(Json(
        flow::update_task_facts(
            s.runtime.harness.as_ref(),
            s.runtime.tracker.as_ref(),
            &clock,
            &id,
            facts,
        )
        .await?,
    ))
}

async fn apply_adjustment(
    State(s): State<AssistantState>,
    Json(input): Json<AdjustStockInput>,
) -> Result<Json<Receipt>, ApiError> {
    let clock = SystemClock;
    Ok(Json(
        flow::apply_stock_adjustment(
            s.runtime.products.as_ref(),
            s.runtime.harness.as_ref(),
            &clock,
            input,
        )
        .await?,
    ))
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
    Ok(Json(
        flow::undo_receipt(
            s.runtime.products.as_ref(),
            s.runtime.harness.as_ref(),
            &clock,
            &id,
            input,
        )
        .await?,
    ))
}

async fn list_audits(State(s): State<AssistantState>) -> Result<Json<Vec<AuditEntry>>, ApiError> {
    Ok(Json(flow::list_audits(s.runtime.harness.as_ref()).await?))
}
