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

/// Paths that stay reachable without a session: the login page itself plus the
/// static/PWA assets needed to render it.
fn is_public_page(path: &str) -> bool {
    matches!(
        path,
        "/login"
            | "/main.css"
            | "/sw.js"
            | "/manifest.json"
            | "/icon-192.svg"
            | "/icon-512.svg"
            | "/favicon.ico"
            | "/robots.txt"
    ) || path.starts_with("/assets/")
        || path.starts_with("/fonts/")
        || path.starts_with("/wasm/") // dev/dx build module path
}

/// Percent-encode the post-login destination carried in `/login?next=…`.
fn redirect_encoding(target: &str) -> String {
    target
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Middleware: every `/api/*` request except `/api/v1/auth/*` needs a valid
/// session cookie or the password header. Unauthenticated HTML page requests
/// (e.g. a shared link) are redirected to `/login` so the app never renders
/// server-function 401 errors. Public assets and `/login` pass through.
pub async fn require_auth(
    State(auth): State<Arc<AuthState>>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let token = cookie_value(&req, COOKIE_NAME);
    let pw = header_password(&req);

    if !path.starts_with("/api/") {
        let is_page = matches!(req.method().as_str(), "GET" | "HEAD");
        if !is_page || is_public_page(path) || auth.authorize(token.as_deref(), pw.as_deref()) {
            return next.run(req).await;
        }
        let next = redirect_encoding(
            req.uri()
                .path_and_query()
                .map(|p| p.as_str())
                .unwrap_or("/"),
        );
        return (
            StatusCode::SEE_OTHER,
            [(header::LOCATION, format!("/login?next={next}"))],
        )
            .into_response();
    }

    if path.starts_with("/api/v1/auth/") {
        return next.run(req).await;
    }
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

#[cfg(test)]
mod tests {
    use super::{is_public_page, redirect_encoding};

    #[test]
    fn redirect_target_is_percent_encoded() {
        assert_eq!(redirect_encoding("/"), "%2F");
        assert_eq!(redirect_encoding("/inventory/A001"), "%2Finventory%2FA001");
        assert_eq!(
            redirect_encoding("/inventory?q=coca%20cola&x=1"),
            "%2Finventory%3Fq%3Dcoca%2520cola%26x%3D1"
        );
    }

    #[test]
    fn public_pages_cover_login_and_assets_only() {
        for p in [
            "/login",
            "/main.css",
            "/sw.js",
            "/manifest.json",
            "/assets/orbe-api.js",
            "/wasm/orbe-api.js",
            "/fonts/Poppins.woff2",
            "/icon-192.svg",
        ] {
            assert!(is_public_page(p), "{p} should be public");
        }
        for p in ["/", "/inventory", "/inventory/A001", "/inventory/new"] {
            assert!(!is_public_page(p), "{p} should require login");
        }
    }
}
