//! Admin endpoints (P4): logical backup + restore.
//!
//! Protected by the same auth middleware as every `/api/*` route except
//! `/api/v1/auth/*`. Flow owns validation and the portable envelope.

use axum::{
    extract::{DefaultBodyLimit, State},
    routing::{get, post},
    Json, Router,
};

use crate::flow::{
    self,
    backup::{BackupEnvelope, RestoreReport},
};
use crate::gate::Runtime;
use crate::wire::inventory::ApiError;

#[derive(Clone)]
pub struct AdminState {
    pub runtime: Runtime,
}

pub fn router(state: AdminState) -> Router {
    Router::new()
        .route("/backup", get(backup))
        .route("/restore", post(restore))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .with_state(state)
}

async fn backup(State(s): State<AdminState>) -> Result<Json<BackupEnvelope>, ApiError> {
    Ok(Json(
        flow::backup::export_backup(s.runtime.backup.as_ref()).await?,
    ))
}

async fn restore(
    State(s): State<AdminState>,
    Json(envelope): Json<BackupEnvelope>,
) -> Result<Json<RestoreReport>, ApiError> {
    let report = flow::backup::restore_backup(s.runtime.backup.as_ref(), &envelope).await?;
    s.runtime.invalidate_context();
    Ok(Json(report))
}
