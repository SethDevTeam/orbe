//! Minimal test authentication (explicit user request; overrides C6 for P1).
//!
//! One shared password (`ORBE_PASSWORD`, default `123` for local testing),
//! in-memory session tokens, cookie `orbe_session` or header
//! `x-orbe-password` (CLI/smoke). No users, no roles, no persistence: restart
//! invalidates sessions. Clearly marked as test-grade.

use std::collections::HashSet;
use std::sync::Mutex;

use crate::core::new_id;

pub const PASSWORD_ENV: &str = "ORBE_PASSWORD";
pub const COOKIE_NAME: &str = "orbe_session";
pub const HEADER_NAME: &str = "x-orbe-password";

pub struct AuthState {
    password: String,
    tokens: Mutex<HashSet<String>>,
}

impl AuthState {
    pub fn new(password: impl Into<String>) -> Self {
        Self {
            password: password.into(),
            tokens: Mutex::new(HashSet::new()),
        }
    }

    /// `ORBE_PASSWORD` or the test default `123`.
    pub fn from_env() -> Self {
        let password = std::env::var(PASSWORD_ENV).unwrap_or_else(|_| "123".into());
        if std::env::var(PASSWORD_ENV).is_err() {
            tracing::warn!("{PASSWORD_ENV} unset — using test password `123`");
        }
        Self::new(password)
    }

    pub fn check_password(&self, candidate: &str) -> bool {
        !candidate.is_empty() && candidate == self.password
    }

    /// Issue a session token for a correct password.
    pub fn login(&self, candidate: &str) -> Option<String> {
        if !self.check_password(candidate) {
            return None;
        }
        let token = new_id("sess");
        self.tokens.lock().unwrap().insert(token.clone());
        Some(token)
    }

    pub fn valid_token(&self, token: &str) -> bool {
        !token.is_empty() && self.tokens.lock().unwrap().contains(token)
    }

    pub fn logout(&self, token: &str) {
        self.tokens.lock().unwrap().remove(token);
    }

    /// Accepts an active session token or the shared test password header.
    pub fn authorize(&self, token: Option<&str>, password_header: Option<&str>) -> bool {
        token.is_some_and(|t| self.valid_token(t))
            || password_header.is_some_and(|p| self.check_password(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_issues_revocable_tokens_and_accepts_password_header() {
        let auth = AuthState::new("123");
        assert!(!auth.check_password("nope"));
        assert!(!auth.check_password(""));
        assert!(auth.check_password("123"));

        let token = auth.login("123").unwrap();
        assert!(auth.valid_token(&token));
        assert!(!auth.valid_token("bogus"));
        assert!(auth.authorize(Some(&token), None));
        assert!(auth.authorize(None, Some("123")));
        assert!(auth.authorize(Some(&token), Some("123")));
        assert!(!auth.authorize(None, None));
        assert!(!auth.authorize(Some("bogus"), None));
        assert!(!auth.authorize(None, Some("wrong")));

        auth.logout(&token);
        assert!(!auth.valid_token(&token));
        assert!(!auth.authorize(Some(&token), None));
        assert!(auth.login("wrong").is_none());
    }
}
