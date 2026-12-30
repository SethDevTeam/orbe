//! Inventory REST handlers.
//!
//! V1 ⊥: this module imports `crate::flow`, never `crate::gate::surreal`.
//! V6: error mapping happens here — `FlowError::Domain` → 400/422,
//! `FlowError::Repo(NotFound)` → 404, `UniqueViolation` → 409, other → 500.

use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::Engine as _;
use serde::Deserialize;

use crate::core::{
    Category, MovementKind, NewCategory, NewProduct, NewSupplier, Product, StockMovement, Supplier,
};
use crate::flow::{self, FlowError};
use crate::gate::ports::{CategoryRepo, MovementLog, SupplierRepo};
use crate::gate::Runtime;

/// Shared state for every inventory handler.
#[derive(Clone)]
pub struct InventoryState {
    pub runtime: Runtime,
}

pub fn router(state: InventoryState) -> Router {
    Router::new()
        .route("/products", get(list).post(create))
        .route("/products/{id}", get(get_one).put(update).delete(remove))
        .route("/products/{id}/stock", post(adjust))
        .route("/products/{id}/movements", get(movements))
        .route("/alerts", get(alerts))
        .route("/categories", get(list_categories).post(create_category))
        .route(
            "/categories/{slug}",
            get(get_category).delete(remove_category),
        )
        .route("/suppliers", get(list_suppliers).post(create_supplier))
        .route("/suppliers/{id}", get(get_supplier).delete(remove_supplier))
        .route("/products/{id}/image", post(upload_image))
        .route("/products/{id}/image/thumb", get(image_thumb))
        .route("/products/{id}/image/zoom", get(image_zoom))
        .route("/products/{id}/image/original", get(image_original))
        .route("/images", get(list_images))
        .layer(DefaultBodyLimit::max(26 * 1024 * 1024))
        .with_state(state)
}

// ── Handlers ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: Option<String>,
}

async fn list(
    State(s): State<InventoryState>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Vec<Product>>, ApiError> {
    let items = match q.q.as_deref() {
        Some(term) if !term.trim().is_empty() => {
            flow::search_products(s.runtime.products.as_ref(), term).await?
        }
        _ => flow::list_products(s.runtime.products.as_ref()).await?,
    };
    Ok(Json(items))
}

async fn alerts(State(s): State<InventoryState>) -> Result<Json<Vec<Product>>, ApiError> {
    Ok(Json(
        flow::low_stock_alerts(s.runtime.products.as_ref()).await?,
    ))
}

async fn get_one(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<Json<Product>, ApiError> {
    Ok(Json(
        flow::get_product(s.runtime.products.as_ref(), &id).await?,
    ))
}

#[derive(Deserialize)]
struct CreateBody {
    sku: String,
    name: String,
    price_cents: i64,
    stock: i32,
    min_stock: i32,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    supplier: Option<String>,
}

async fn create(
    State(s): State<InventoryState>,
    Json(b): Json<CreateBody>,
) -> Result<Response, ApiError> {
    let new = NewProduct {
        sku: b.sku,
        name: b.name,
        price_cents: b.price_cents,
        stock: b.stock,
        min_stock: b.min_stock,
        category: b.category,
        supplier: b.supplier,
    };
    let product = flow::create_product(s.runtime.products.as_ref(), new).await?;
    Ok((StatusCode::CREATED, Json(product)).into_response())
}

async fn update(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
    Json(b): Json<UpdateBody>,
) -> Result<Json<Product>, ApiError> {
    // PUT replaces editable fields (name, price, min_stock). Stock is managed
    // via the /stock endpoint, so preserve the existing stock value.
    let existing = flow::get_product(s.runtime.products.as_ref(), &id).await?;
    let patch = NewProduct {
        sku: id.clone(),
        name: b.name,
        price_cents: b.price_cents,
        stock: existing.stock,
        min_stock: b.min_stock,
        category: b.category.or(existing.category),
        supplier: b.supplier.or(existing.supplier),
    };
    Ok(Json(
        flow::update_product(s.runtime.products.as_ref(), &id, patch).await?,
    ))
}

#[derive(Deserialize)]
struct UpdateBody {
    name: String,
    price_cents: i64,
    min_stock: i32,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    supplier: Option<String>,
}

async fn remove(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    flow::delete_product(s.runtime.products.as_ref(), &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct AdjustBody {
    kind: MovementKind,
    qty: i32,
    reason: String,
}

#[derive(serde::Serialize)]
struct AdjustResponse {
    product: Product,
    movement: StockMovement,
}

async fn adjust(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
    Json(b): Json<AdjustBody>,
) -> Result<Json<AdjustResponse>, ApiError> {
    let (product, movement) =
        flow::adjust_stock(s.runtime.products.as_ref(), &id, b.kind, b.qty, &b.reason).await?;
    Ok(Json(AdjustResponse { product, movement }))
}

async fn movements(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<StockMovement>>, ApiError> {
    Ok(Json(
        MovementLog::list_for_product(s.runtime.movements.as_ref(), &id)
            .await
            .map_err(FlowError::from)?,
    ))
}

// ── Catalog: categories ──────────────────────────────────────────────────

async fn list_categories(State(s): State<InventoryState>) -> Result<Json<Vec<Category>>, ApiError> {
    Ok(Json(
        flow::list_categories(s.runtime.categories.as_ref()).await?,
    ))
}

async fn get_category(
    State(s): State<InventoryState>,
    Path(slug): Path<String>,
) -> Result<Json<Category>, ApiError> {
    Ok(Json(
        CategoryRepo::get(s.runtime.categories.as_ref(), &slug)
            .await
            .map_err(FlowError::from)?,
    ))
}

async fn create_category(
    State(s): State<InventoryState>,
    Json(b): Json<NewCategory>,
) -> Result<Response, ApiError> {
    let c = flow::create_category(s.runtime.categories.as_ref(), b).await?;
    Ok((StatusCode::CREATED, Json(c)).into_response())
}

async fn remove_category(
    State(s): State<InventoryState>,
    Path(slug): Path<String>,
) -> Result<StatusCode, ApiError> {
    flow::delete_category(s.runtime.categories.as_ref(), &slug).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Catalog: suppliers ───────────────────────────────────────────────────

async fn list_suppliers(State(s): State<InventoryState>) -> Result<Json<Vec<Supplier>>, ApiError> {
    Ok(Json(
        flow::list_suppliers(s.runtime.suppliers.as_ref()).await?,
    ))
}

async fn get_supplier(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<Json<Supplier>, ApiError> {
    Ok(Json(
        SupplierRepo::get(s.runtime.suppliers.as_ref(), &id)
            .await
            .map_err(FlowError::from)?,
    ))
}

async fn create_supplier(
    State(s): State<InventoryState>,
    Json(b): Json<NewSupplier>,
) -> Result<Response, ApiError> {
    let sup = flow::create_supplier(s.runtime.suppliers.as_ref(), b).await?;
    Ok((StatusCode::CREATED, Json(sup)).into_response())
}

async fn remove_supplier(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    flow::delete_supplier(s.runtime.suppliers.as_ref(), &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Product images: upload + optimization, thumb / XL zoom / original ────

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::STANDARD;

async fn upload_image(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    // Product must exist (404 otherwise).
    flow::get_product(s.runtime.products.as_ref(), &id).await?;
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/png")
        .to_string();
    let bytes = body.to_vec();
    let processed =
        tokio::task::spawn_blocking(move || crate::gate::images::process_blocking(&bytes, &mime))
            .await
            .map_err(|e| FlowError::Verification(format!("image task: {e}")))?
            .map_err(|reason| FlowError::Invalid {
                field: "image",
                reason,
            })?;
    let stored = crate::gate::StoredImage {
        product_id: id.clone(),
        thumb: B64.encode(&processed.thumb_webp),
        xl: B64.encode(&processed.xl_jpeg),
        original: Some(B64.encode(&processed.original)),
        mime_original: Some(processed.mime_original.clone()),
        thumb_bytes: processed.thumb_bytes as i64,
        xl_bytes: processed.xl_bytes as i64,
        original_bytes: processed.original_bytes as i64,
    };
    crate::gate::ProductImageRepo::put(s.runtime.images.as_ref(), &stored)
        .await
        .map_err(FlowError::from)?;
    Ok(Json(serde_json::json!({
        "product_id": id,
        "thumb_url": format!("/api/v1/inventory/products/{id}/image/thumb"),
        "zoom_url": format!("/api/v1/inventory/products/{id}/image/zoom"),
        "original_url": format!("/api/v1/inventory/products/{id}/image/original"),
        "bytes": {
            "thumb": processed.thumb_bytes,
            "xl": processed.xl_bytes,
            "original": processed.original_bytes,
        }
    })))
}

async fn serve_image(s: &InventoryState, id: &str, which: ImageKind) -> Result<Response, ApiError> {
    let img = crate::gate::ProductImageRepo::get(s.runtime.images.as_ref(), id)
        .await
        .map_err(FlowError::from)?
        .ok_or_else(|| FlowError::from(crate::gate::RepoError::NotFound(format!("image:{id}"))))?;
    let (data, mime) = match which {
        ImageKind::Thumb => (img.thumb, "image/webp".to_string()),
        ImageKind::Zoom => (img.xl, "image/jpeg".to_string()),
        ImageKind::Original => (
            img.original.unwrap_or(img.xl),
            img.mime_original.unwrap_or_else(|| "image/jpeg".into()),
        ),
    };
    let bytes = B64
        .decode(data.as_bytes())
        .map_err(|e| FlowError::Verification(format!("stored image decode: {e}")))?;
    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "private, max-age=0, must-revalidate")
        .body(Body::from(bytes))
        .map_err(|e| FlowError::Verification(e.to_string()))?;
    Ok(resp)
}

#[derive(Clone, Copy)]
enum ImageKind {
    Thumb,
    Zoom,
    Original,
}

async fn image_thumb(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    serve_image(&s, &id, ImageKind::Thumb).await
}

async fn image_zoom(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    serve_image(&s, &id, ImageKind::Zoom).await
}

async fn image_original(
    State(s): State<InventoryState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    serve_image(&s, &id, ImageKind::Original).await
}

/// Ids of products that have an image (UI skips thumbnails for the rest).
async fn list_images(State(s): State<InventoryState>) -> Result<Json<serde_json::Value>, ApiError> {
    let ids = flow::list_image_ids(s.runtime.images.as_ref()).await?;
    Ok(Json(serde_json::json!({ "ids": ids })))
}

// ── Error mapping (V6) ───────────────────────────────────────────────────

pub struct ApiError(FlowError);

impl From<FlowError> for ApiError {
    fn from(e: FlowError) -> Self {
        Self(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match &self.0 {
            FlowError::Domain(_) => (StatusCode::UNPROCESSABLE_ENTITY, self.0.to_string()),
            FlowError::Repo(crate::gate::RepoError::NotFound(id)) => {
                (StatusCode::NOT_FOUND, format!("not found: {id}"))
            }
            FlowError::Repo(crate::gate::RepoError::UniqueViolation(msg)) => {
                (StatusCode::CONFLICT, format!("unique: {msg}"))
            }
            FlowError::Repo(crate::gate::RepoError::Backend(msg)) => {
                tracing::error!(error = %msg, "repo backend error");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
            }
            FlowError::Conflict(msg) => (StatusCode::CONFLICT, format!("conflict: {msg}")),
            FlowError::Invalid { .. } => (StatusCode::UNPROCESSABLE_ENTITY, self.0.to_string()),
            FlowError::Model(msg) => {
                tracing::error!(error = %msg, "decision model error");
                (StatusCode::SERVICE_UNAVAILABLE, format!("model: {msg}"))
            }
            FlowError::Verification(msg) => {
                tracing::error!(error = %msg, "verification failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("verification failed: {msg}"),
                )
            }
        };
        (status, body).into_response()
    }
}
