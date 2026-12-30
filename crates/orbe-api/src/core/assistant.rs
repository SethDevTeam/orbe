//! Assistant harness domain types.
//!
//! Pure rules for deterministic task states (C20), receipts/undo handles
//! (C19), events, audit entries, leases (C25) and the time budget (C21).
//! Nothing here touches storage or a model: the harness computes states.

use std::sync::atomic::{AtomicU32, Ordering};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::MovementKind;

pub const HARD_CAP_SECS: u32 = 1800;
pub const LEASE_TTL_SECS: i64 = 60;

// AtomicU32 (not U64): wasm32 without the atomics feature has no 64-bit atomics.
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// Process-local unique id (`<prefix>-<ms-hex>-<n>`). The in-memory DB resets
/// with the process, so no cross-run collision is possible.
pub fn new_id(prefix: &str) -> String {
    let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{:x}-{n}", Utc::now().timestamp_millis())
}

/// Exactly one of four deterministic task states (C20).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TaskState {
    Working,
    Checking,
    Ready,
    NeedsDecision,
}

/// Facts the harness derives, never a model. The state is a pure function of them.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskFacts {
    pub requires_decision: bool,
    pub has_plan: bool,
    pub checks_passed: bool,
    pub applied: bool,
    pub verified: bool,
}

/// Deterministic state computation (C20).
pub fn compute_task_state(f: &TaskFacts) -> TaskState {
    if f.requires_decision {
        TaskState::NeedsDecision
    } else if f.applied && f.verified && f.checks_passed {
        TaskState::Ready
    } else if f.checks_passed || f.applied {
        TaskState::Checking
    } else {
        TaskState::Working
    }
}

/// Budget class of a task (C21).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum TaskKind {
    /// Simple data update: `< 5 s`.
    Simple,
    /// Planned work: `<= 1 h`, but never past the 30-minute hard cap.
    Planned,
}

impl TaskKind {
    pub fn budget_secs(self) -> u32 {
        match self {
            TaskKind::Simple => 5,
            TaskKind::Planned => 3600,
        }
    }

    /// Effective cap: the kind budget clamped by the 30-minute hard cap.
    pub fn effective_cap_secs(self) -> u32 {
        self.budget_secs().min(HARD_CAP_SECS)
    }
}

/// `Some(warning)` when the estimate exceeds the budget; the task must be
/// split and the user warned instead of overrunning (C21, V15).
pub fn budget_warning(kind: TaskKind, estimated_secs: u32) -> Option<String> {
    let cap = kind.effective_cap_secs();
    (estimated_secs > cap).then(|| {
        format!("estimado {estimated_secs}s excede el presupuesto de {cap}s — dividir la tarea")
    })
}

/// Input for `assistant.submit_task`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskRequest {
    pub title: String,
    #[serde(default = "default_kind")]
    pub kind: TaskKind,
    #[serde(default)]
    pub estimated_secs: u32,
    /// Destructive / bulk actions need explicit human approval (C19).
    #[serde(default)]
    pub requires_approval: bool,
}

fn default_kind() -> TaskKind {
    TaskKind::Simple
}

/// A queued assistant task. Mirrors a `br` issue when a queue is configured.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub kind: TaskKind,
    pub state: TaskState,
    pub estimated_secs: u32,
    pub split_warning: Option<String>,
    /// External `br` issue id when the task was mirrored to the tracker.
    pub br_id: Option<String>,
    pub facts: TaskFacts,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// One before → after field change. Enough to verify AND to undo.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Change {
    pub field: String,
    pub before: String,
    pub after: String,
}

/// Typed inverse action carried by a receipt (V12).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum UndoAction {
    AdjustStock {
        product_id: String,
        kind: MovementKind,
        qty: i32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct UndoHandle {
    pub receipt_id: String,
    pub action: UndoAction,
}

/// Minimal domain event payload (`id`, `changed_fields`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventPayload {
    pub id: String,
    pub changed_fields: Vec<String>,
}

/// Domain event envelope (docs/modules.md §2).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub id: String,
    pub name: String,
    pub at: DateTime<Utc>,
    pub actor: String,
    pub subject: String,
    pub payload: EventPayload,
    pub receipt_id: String,
}

/// Result of a dry-run or applied mutation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Receipt {
    pub id: String,
    pub op_name: String,
    pub idempotency_key: String,
    pub actor: String,
    pub task_id: Option<String>,
    pub dry_run: bool,
    pub applied_at: DateTime<Utc>,
    pub changes: Vec<Change>,
    pub events: Vec<Event>,
    pub undo: UndoHandle,
    pub rolled_back: bool,
    pub rolled_back_at: Option<DateTime<Utc>>,
    /// Wall time of the applied operation in ms (cost/latency visible, D18).
    #[serde(default)]
    pub latency_ms: u64,
}

/// One row of the module audit trail.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AuditEntry {
    pub id: String,
    pub at: DateTime<Utc>,
    pub actor: String,
    pub op_name: String,
    pub idempotency_key: String,
    pub reason: String,
    pub receipt_id: String,
    pub undo: UndoHandle,
}

/// One writer per resource (C25, V13). Expires so a crashed task never blocks forever.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lease {
    pub resource: String,
    pub holder: String,
    pub task_id: Option<String>,
    pub expires_at: DateTime<Utc>,
}

impl Lease {
    pub fn is_active(&self, now: DateTime<Utc>) -> bool {
        self.expires_at > now
    }
}

/// Input for `inventory.adjust_stock` through the harness.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdjustStockInput {
    pub idempotency_key: String,
    pub actor: String,
    #[serde(default)]
    pub task_id: Option<String>,
    pub product_id: String,
    pub kind: MovementKind,
    pub qty: i32,
    pub reason: String,
    #[serde(default)]
    pub dry_run: bool,
}

/// Input for undoing a receipt.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UndoInput {
    pub actor: String,
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_deterministic_from_facts() {
        let mut f = TaskFacts::default();
        assert_eq!(compute_task_state(&f), TaskState::Working);

        f.checks_passed = true;
        assert_eq!(compute_task_state(&f), TaskState::Checking);

        f.applied = true;
        assert_eq!(compute_task_state(&f), TaskState::Checking);

        f.verified = true;
        assert_eq!(compute_task_state(&f), TaskState::Ready);

        f.requires_decision = true;
        assert_eq!(compute_task_state(&f), TaskState::NeedsDecision);
    }

    #[test]
    fn budget_warns_and_splits() {
        assert!(budget_warning(TaskKind::Simple, 5).is_none());
        assert!(budget_warning(TaskKind::Simple, 6).is_some());
        assert!(budget_warning(TaskKind::Planned, 1800).is_none());
        let w = budget_warning(TaskKind::Planned, 1801).unwrap();
        assert!(w.contains("1800"));
        let w = budget_warning(TaskKind::Planned, 4000).unwrap();
        assert!(w.contains("1800"), "hard cap clamps the 1 h planned budget");
    }

    #[test]
    fn ids_are_unique_and_prefixed() {
        let a = new_id("task");
        let b = new_id("task");
        assert_ne!(a, b);
        assert!(a.starts_with("task-"));
    }

    #[test]
    fn lease_expires() {
        let now = Utc::now();
        let lease = Lease {
            resource: "product:A1".into(),
            holder: "t1".into(),
            task_id: Some("t1".into()),
            expires_at: now + chrono::Duration::seconds(LEASE_TTL_SECS),
        };
        assert!(lease.is_active(now));
        assert!(!lease.is_active(now + chrono::Duration::seconds(LEASE_TTL_SECS + 1)));
    }
}
