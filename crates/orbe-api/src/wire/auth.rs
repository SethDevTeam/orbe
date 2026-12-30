//! Minimal auth endpoints + middleware (test-grade password, no users).
//!
//! Protected: every `/api/*` path except `/api/v1/auth/*` (REST, server fns).
//! Allowed credentials: session cookie `orbe_session` (browser login) or
//! header `x-orbe-password` (CLI/smoke). HTML shell stays public; the login
//! page posts the password and receives the HttpOnly cookie.

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::gate::auth::{AuthState, COOKIE_NAME, HEADER_NAME};

pub fn router(state: Arc<AuthState>) -> Router {
    Router::new()
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/status", get(status))
        .with_state(state)
}

#[derive(Deserialize)]
struct LoginBody {
    password: String,
}

#[derive(Serialize)]
struct StatusBody {
    authenticated: bool,
}

fn cookie_value(req: &Request, name: &str) -> Option<String> {
    let raw = req.headers().get(header::COOKIE)?.to_str().ok()?;
    raw.split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

fn header_password(req: &Request) -> Option<String> {
    req.headers()
        .get(HEADER_NAME)
        .and_then(|v| v.to_str().ok())
        .map(String::from)
}

async fn login(State(auth): State<Arc<AuthState>>, Json(body): Json<LoginBody>) -> Response {
    match auth.login(&body.password) {
        Some(token) => {
            let cookie = format!("{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/");
            let mut resp =
                (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
            if let Ok(v) = HeaderValue::from_str(&cookie) {
                resp.headers_mut().insert(header::SET_COOKIE, v);
            }
            resp
        }
        None => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "invalid password" })),
        )
            .into_response(),
    }
}

async fn logout(State(auth): State<Arc<AuthState>>, req: Request) -> Response {
    if let Some(token) = cookie_value(&req, COOKIE_NAME) {
        auth.logout(&token);
    }
    let mut resp = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_static("orbe_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0"),
    );
    resp
}

async fn status(State(auth): State<Arc<AuthState>>, req: Request) -> Json<StatusBody> {
    let token = cookie_value(&req, COOKIE_NAME);
    let pw = header_password(&req);
    Json(StatusBody {
        authenticated: auth.authorize(token.as_deref(), pw.as_deref()),
    })
}

/// Middleware: every `/api/*` request except `/api/v1/auth/*` needs a valid
/// session cookie or the password header. Non-API paths (SSR shell, assets)
/// pass through; data endpoints still authorize.
pub async fn require_auth(
    State(auth): State<Arc<AuthState>>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let protected = path.starts_with("/api/") && !path.starts_with("/api/v1/auth/");
    if !protected {
        return next.run(req).await;
    }
    let token = cookie_value(&req, COOKIE_NAME);
    let pw = header_password(&req);
    if auth.authorize(token.as_deref(), pw.as_deref()) {
        next.run(req).await
    } else {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "authentication required" })),
        )
            .into_response()
    }
}
