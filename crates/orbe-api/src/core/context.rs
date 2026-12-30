//! App context ("ojos" del orbe — D14).
//!
//! Pure rules for the app-native snapshot the assistant reads: route, visible
//! entities, selection, form, recent events/tasks, DOM/a11y. Visual capture is
//! opt-in only; sensitive form fields are redacted; every snapshot fits a
//! byte budget; a small cache reuses a fresh snapshot until an event dirties it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Default snapshot budget (bytes of JSON).
pub const CONTEXT_BUDGET_BYTES: usize = 4096;
/// A cached snapshot is fresh for this long unless an event invalidates it.
pub const CONTEXT_TTL_SECS: i64 = 10;

/// Privacy switches. App context is on (with a visible indicator); visual
/// capture is off until the user opts in.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Consent {
    #[serde(default = "default_true")]
    pub app_context: bool,
    #[serde(default)]
    pub visual_capture: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Consent {
    fn default() -> Self {
        Self {
            app_context: true,
            visual_capture: false,
        }
    }
}

/// What the user is pointing at.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextSelection {
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
}

/// One form field the user is editing. Sensitive fields never leave the form
/// unredacted.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FormField {
    pub name: String,
    #[serde(default)]
    pub value: String,
}

/// The form currently open (if any).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FormState {
    pub name: String,
    #[serde(default)]
    pub fields: Vec<FormField>,
}

/// Accessibility-tree subset captured from the DOM (roles + names only).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomNode {
    pub role: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub children: Vec<DomNode>,
}

/// A product (or other entity) visible on screen.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextEntity {
    pub kind: String,
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub summary: String,
}

/// Recent domain event reduced to what the assistant needs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextEvent {
    pub name: String,
    pub at: DateTime<Utc>,
    pub actor: String,
    pub subject: String,
}

/// Recent task reduced to what the assistant needs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContextTask {
    pub id: String,
    pub title: String,
    pub state: String,
}

/// On-demand visual capture request. Only honoured with explicit consent.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct VisualCapture {
    #[serde(default)]
    pub note: Option<String>,
}

/// Frozen snapshot of app state handed to the assistant.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AppContext {
    pub id: String,
    pub captured_at: DateTime<Utc>,
    pub route: String,
    pub visible_entities: Vec<ContextEntity>,
    pub selection: Option<ContextSelection>,
    pub form: Option<FormState>,
    pub recent_events: Vec<ContextEvent>,
    pub recent_tasks: Vec<ContextTask>,
    pub dom: Option<DomNode>,
    pub visual: Option<VisualCapture>,
    /// Names of form fields whose values were replaced by `[redacted]`.
    pub redacted_fields: Vec<String>,
    pub consent: Consent,
    pub budget_bytes: usize,
    pub bytes_used: usize,
    /// Sections trimmed to fit the budget, in trimming order.
    pub truncated: Vec<String>,
    pub privacy_line: String,
}

/// Sensitive field matcher. Conservative: only credential / payment names.
pub fn is_sensitive_field(name: &str) -> bool {
    let n = name.to_lowercase();
    const NEEDLES: &[&str] = &[
        "password",
        "passwd",
        "secret",
        "token",
        "cvv",
        "credit_card",
        "card_number",
        "api_key",
        "nip",
        "pin",
    ];
    NEEDLES.iter().any(|k| n.contains(k)) || n == "clave" || n == "contrasena" || n == "contraseña"
}

/// Replace sensitive values with `[redacted]`, returning the redacted names.
pub fn redact_form(form: &mut FormState) -> Vec<String> {
    let mut names = Vec::new();
    for f in &mut form.fields {
        if is_sensitive_field(&f.name) {
            if f.value != "[redacted]" {
                f.value = "[redacted]".into();
            }
            names.push(f.name.clone());
        }
    }
    names
}

/// Visual capture is opt-in: request without `consent.visual_capture` is a
/// validation error, never a silent bypass.
pub fn validate_visual_consent(
    visual: &Option<VisualCapture>,
    consent: &Consent,
) -> Result<(), &'static str> {
    if visual.is_some() && !consent.visual_capture {
        return Err("visual capture requires explicit consent");
    }
    Ok(())
}

fn serialized_len(ctx: &AppContext) -> usize {
    serde_json::to_string(ctx).map(|s| s.len()).unwrap_or(0)
}

/// Trim `ctx` until its JSON fits `max_bytes`, dropping low-value sections
/// first: DOM → visible entities (tail) → events (oldest) → tasks (tail).
/// Returns the names of the trimmed sections (also stored in `ctx.truncated`).
pub fn trim_to_budget(ctx: &mut AppContext, max_bytes: usize) -> Vec<String> {
    ctx.budget_bytes = max_bytes;
    ctx.truncated.clear();

    let mut trimmed = Vec::new();
    // Keep header fields (route, selection, form, privacy) — trimming those
    // would lose the meaning of the snapshot. Stop when only essentials remain.
    loop {
        if serialized_len(ctx) <= max_bytes {
            break;
        }
        if ctx.dom.take().is_some() {
            trimmed.push("dom".into());
            continue;
        }
        if ctx.visible_entities.pop().is_some() {
            if trimmed.last().map(String::as_str) != Some("visible_entities") {
                trimmed.push("visible_entities".into());
            }
            continue;
        }
        if !ctx.recent_events.is_empty() {
            ctx.recent_events.pop();
            if trimmed.last().map(String::as_str) != Some("recent_events") {
                trimmed.push("recent_events".into());
            }
            continue;
        }
        if !ctx.recent_tasks.is_empty() {
            ctx.recent_tasks.pop();
            if trimmed.last().map(String::as_str) != Some("recent_tasks") {
                trimmed.push("recent_tasks".into());
            }
            continue;
        }
        break;
    }
    ctx.bytes_used = serialized_len(ctx);
    ctx.truncated = trimmed.clone();
    trimmed
}

/// Build the user-facing privacy line (visible indicator).
pub fn privacy_line(
    entities: usize,
    events: usize,
    tasks: usize,
    redacted: usize,
    visual: bool,
) -> String {
    format!(
        "Contexto leído de esta app: {entities} entidades, {events} eventos, {tasks} tareas; \
         {redacted} campos sensibles redactados; captura visual: {}",
        if visual {
            "solicitada con permiso"
        } else {
            "no"
        }
    )
}

/// Small cache for the snapshot. Fresh while within `ttl` and not dirtied by
/// a domain event (C14/D14: event-driven invalidation).
#[derive(Clone, Debug, Default)]
pub struct ContextCache {
    last: Option<AppContext>,
    /// Scope that produced the cached snapshot (`route|search`), so a different
    /// view never reuses another view's visible entities.
    scope: String,
    dirty: bool,
}

impl ContextCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Snapshot if still fresh for `scope` (not dirty and `captured_at + ttl > now`).
    pub fn fresh(&self, scope: &str, now: DateTime<Utc>, ttl_secs: i64) -> Option<&AppContext> {
        if self.dirty || self.scope != scope {
            return None;
        }
        let snap = self.last.as_ref()?;
        (snap.captured_at + chrono::Duration::seconds(ttl_secs) > now).then_some(snap)
    }

    pub fn store(&mut self, scope: &str, ctx: AppContext) {
        self.scope = scope.to_string();
        self.last = Some(ctx);
        self.dirty = false;
    }

    /// Any domain event invalidates the cached snapshot (re-read next time).
    pub fn invalidate_on_event(&mut self, _event: &ContextEvent) {
        self.dirty = true;
    }

    pub fn invalidate(&mut self) {
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::new_id;

    fn ctx() -> AppContext {
        let now = Utc::now();
        AppContext {
            id: new_id("ctx"),
            captured_at: now,
            route: "/inventory".into(),
            visible_entities: (0..5)
                .map(|i| ContextEntity {
                    kind: "product".into(),
                    id: format!("P{i}"),
                    label: format!("Producto {i}"),
                    summary: "stock 10".into(),
                })
                .collect(),
            selection: Some(ContextSelection {
                kind: "product".into(),
                id: "P0".into(),
                label: None,
            }),
            form: Some(FormState {
                name: "product-form".into(),
                fields: vec![
                    FormField {
                        name: "name".into(),
                        value: "Arroz".into(),
                    },
                    FormField {
                        name: "password".into(),
                        value: "hunter2".into(),
                    },
                    FormField {
                        name: "api_key".into(),
                        value: "sk-123".into(),
                    },
                ],
            }),
            recent_events: (0..4)
                .map(|i| ContextEvent {
                    name: "inventory.stock_adjusted".into(),
                    at: now,
                    actor: "ana".into(),
                    subject: format!("rcpt-{i}"),
                })
                .collect(),
            recent_tasks: (0..3)
                .map(|i| ContextTask {
                    id: format!("task-{i}"),
                    title: "Reponer".into(),
                    state: "working".into(),
                })
                .collect(),
            dom: Some(DomNode {
                role: "main".into(),
                name: Some("Inventario".into()),
                children: (0..8)
                    .map(|i| DomNode {
                        role: "button".into(),
                        name: Some(format!("Acción {i}")),
                        children: vec![],
                    })
                    .collect(),
            }),
            visual: None,
            redacted_fields: vec![],
            consent: Consent::default(),
            budget_bytes: CONTEXT_BUDGET_BYTES,
            bytes_used: 0,
            truncated: vec![],
            privacy_line: String::new(),
        }
    }

    #[test]
    fn redacts_sensitive_fields_and_keeps_normal_ones() {
        let mut form = ctx().form.unwrap();
        let names = redact_form(&mut form);
        assert_eq!(names, vec!["password", "api_key"]);
        assert_eq!(form.fields[0].value, "Arroz");
        assert_eq!(form.fields[1].value, "[redacted]");
        assert_eq!(form.fields[2].value, "[redacted]");
        assert!(is_sensitive_field("Token"));
        assert!(is_sensitive_field("cvv"));
        assert!(!is_sensitive_field("name"));
        assert!(!is_sensitive_field("idempotency_key"));
    }

    #[test]
    fn visual_capture_requires_consent() {
        let visual = Some(VisualCapture { note: None });
        let denied = Consent::default();
        assert!(validate_visual_consent(&visual, &denied).is_err());
        let allowed = Consent {
            app_context: true,
            visual_capture: true,
        };
        assert!(validate_visual_consent(&visual, &allowed).is_ok());
        assert!(validate_visual_consent(&None, &denied).is_ok());
    }

    #[test]
    fn trims_dom_first_then_entities_then_events_then_tasks() {
        let mut c = ctx();
        c.bytes_used = serialized_len(&c);
        assert!(c.bytes_used > 100);

        // Small overrun: only DOM is dropped.
        let mut c1 = c.clone();
        let after_dom = {
            let mut probe = c1.clone();
            probe.dom = None;
            serialized_len(&probe)
        };
        let trimmed = trim_to_budget(&mut c1, after_dom);
        assert_eq!(trimmed, vec!["dom"]);
        assert!(c1.dom.is_none());
        assert_eq!(c1.visible_entities.len(), 5);
        assert!(c1.bytes_used <= after_dom);

        // Tight budget: everything optional goes, selection + form stay.
        let mut c2 = c.clone();
        let trimmed = trim_to_budget(&mut c2, 1);
        assert!(trimmed.contains(&"dom".to_string()));
        assert!(trimmed.contains(&"visible_entities".to_string()));
        assert!(trimmed.contains(&"recent_events".to_string()));
        assert!(trimmed.contains(&"recent_tasks".to_string()));
        assert!(c2.visible_entities.is_empty());
        assert!(c2.recent_events.is_empty());
        assert!(c2.recent_tasks.is_empty());
        assert!(c2.selection.is_some(), "selection is essential");
        assert!(c2.form.is_some(), "form is essential");
        // Ordering: DOM is dropped before entities, entities before events.
        assert_eq!(trimmed[0], "dom");
        assert!(
            trimmed.iter().position(|s| s == "visible_entities")
                < trimmed.iter().position(|s| s == "recent_events")
        );
    }

    #[test]
    fn cache_is_fresh_until_ttl_or_event() {
        let now = Utc::now();
        let mut cache = ContextCache::new();
        cache.store("/inventory|", ctx());
        assert!(cache.fresh("/inventory|", now, CONTEXT_TTL_SECS).is_some());
        assert!(
            cache
                .fresh("/inventory|coca", now, CONTEXT_TTL_SECS)
                .is_none(),
            "different scope must not reuse cached entities"
        );
        assert!(cache
            .fresh(
                "/inventory|",
                now + chrono::Duration::seconds(11),
                CONTEXT_TTL_SECS
            )
            .is_none());

        let mut c = ctx();
        c.captured_at = now;
        cache.store("/inventory|", c);
        cache.invalidate_on_event(&ContextEvent {
            name: "inventory.stock_adjusted".into(),
            at: now,
            actor: "ana".into(),
            subject: "P0".into(),
        });
        assert!(
            cache.fresh("/inventory|", now, CONTEXT_TTL_SECS).is_none(),
            "event invalidates cache"
        );
    }
}
