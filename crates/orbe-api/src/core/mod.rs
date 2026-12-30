//! Orbe · Core domain types.
//!
//! Pure Rust, no I/O, no framework deps. These are the entities that flow
//! through every layer (gate, flow, wire, ui). `id` is always a non-empty
//! String — gate layer converts to/from SurrealDB `Thing`.
//!
//! V2: ∀ Product → sku non-empty, price ≥ 0, stock ≥ 0
//! V3: ∀ Category → slug non-empty, lowercase
//! V5: ∀ StockMovement → qty ≠ 0

pub mod assistant;
pub mod category;
pub mod context;
pub mod decision;
pub mod dirty;
pub mod feedback;
pub mod help;
pub mod home;
pub mod movement;
pub mod orb;
pub mod product;
pub mod supplier;

pub use assistant::{
    budget_warning, compute_task_state, new_id, AdjustStockInput, AuditEntry, Change, Event,
    EventPayload, Lease, Receipt, Task, TaskFacts, TaskKind, TaskRequest, TaskState, UndoAction,
    UndoHandle, UndoInput, HARD_CAP_SECS, LEASE_TTL_SECS,
};
pub use category::{Category, NewCategory};
pub use context::{
    is_sensitive_field, privacy_line, redact_form, trim_to_budget, validate_visual_consent,
    AppContext, Consent, ContextCache, ContextEntity, ContextEvent, ContextSelection, ContextTask,
    DomNode, FormField, FormState, VisualCapture, CONTEXT_BUDGET_BYTES, CONTEXT_TTL_SECS,
};
pub use decision::{
    route, Answer, AnswerValue, ConfidenceBand, DecisionError, DecisionRequest, DecisionResponse,
    Question, RoutedAnswer, Thresholds, DEFAULT_AUTO_THRESHOLD, DEFAULT_CONFIRM_THRESHOLD,
};
pub use dirty::{
    detect_anomalies, normalize, parse_quantity, similarity, AnomalyKind, DetectOptions, Proposal,
    Provenance, Quantity, Unit,
};
pub use feedback::{
    confidence_label, orb_state_for_task, tldr_from_receipt, tldr_from_task, OrbActivity, OrbFeel,
    OrbState, Tldr,
};
pub use help::{
    build_prompt, candidates, detect_patterns, order_options, pattern_target, HelpOption,
    HelpPattern, HelpPrompt, HelpTemplate, HelpTone,
};
pub use home::{
    build_attention, resolve_package, AttentionItem, AttentionKind, DecisionMemoryEntry,
    DecisionOption, DecisionPackage, DecisionStatus, NewDecisionPackage, ResolveDecision,
};
pub use movement::{MovementKind, NewMovement, StockMovement};
pub use orb::{
    OrbHide, CLICK_MAX_DIST, DRAG_THRESHOLD, FLICK_HIDE_PX_S, HIDE_EXTRA_SECS, HIDE_LOCK_SECS,
    HIDE_RETURN_SECS,
};
pub use product::{NewProduct, Product};
pub use supplier::{NewSupplier, Supplier};

/// Domain error returned by entity constructors when invariants fail.
#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("sku must not be empty")]
    EmptySku,
    #[error("name must not be empty")]
    EmptyName,
    #[error("slug must not be empty")]
    EmptySlug,
    #[error("slug must be lowercase: {0}")]
    SlugNotLowercase(String),
    #[error("price must be >= 0")]
    NegativePrice,
    #[error("stock must be >= 0")]
    NegativeStock,
    #[error("supplier must not be empty")]
    EmptySupplier,
    #[error("movement quantity must not be 0")]
    ZeroMovement,
}
