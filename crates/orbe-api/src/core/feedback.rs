//! Orb state + TLDR response contract (D17, D18, SPEC C22).
//!
//! The orb has a small fixed vocabulary (11 feelings, 5 activities) and its
//! state is derived from the harness task state — never guessed. The TLDR is
//! the fixed response order: one-line headline + action, with expandable
//! steps/evidence, confidence, latency and cost.

use serde::{Deserialize, Serialize};

use super::{ConfidenceBand, Receipt, Task, TaskState, UndoAction};

/// 11 orb feelings (visi vocabulary).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OrbFeel {
    Calm,
    Warm,
    Curious,
    Unsure,
    Delighted,
    Startled,
    Angry,
    Deflated,
    Docile,
    Disdainful,
    Neutral,
}

/// 5 orb activities.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OrbActivity {
    Idle,
    Listening,
    Thinking,
    Speaking,
    Working,
}

/// Orb presentation derived from a task state.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OrbState {
    pub feeling: OrbFeel,
    pub activity: OrbActivity,
    pub message: String,
    /// Guide mode: control the orb gazes at / highlights (never blocks/clicks).
    #[serde(default)]
    pub suggested_control: Option<String>,
    /// Show a progress ring (work in flight).
    pub progress: bool,
}

impl OrbState {
    /// Resting mood: calm, idle.
    pub fn idle() -> Self {
        Self {
            feeling: OrbFeel::Calm,
            activity: OrbActivity::Idle,
            message: "Listo para ayudar".into(),
            suggested_control: None,
            progress: false,
        }
    }
}

/// Deterministic orb reaction to a harness task state (C20/D17).
pub fn orb_state_for_task(state: TaskState, suggested_control: Option<&str>) -> OrbState {
    let (feeling, activity, message, progress) = match state {
        TaskState::Working => (OrbFeel::Calm, OrbActivity::Working, "Trabajando", true),
        TaskState::Checking => (OrbFeel::Curious, OrbActivity::Thinking, "Verificando", true),
        TaskState::Ready => (OrbFeel::Delighted, OrbActivity::Idle, "Listo", false),
        TaskState::NeedsDecision => (
            OrbFeel::Unsure,
            OrbActivity::Listening,
            "Necesita tu decisión",
            false,
        ),
    };
    OrbState {
        feeling,
        activity,
        message: message.to_string(),
        suggested_control: suggested_control.map(String::from),
        progress,
    }
}

/// Confidence band → short user label for the TLDR line.
pub fn confidence_label(band: ConfidenceBand) -> &'static str {
    match band {
        ConfidenceBand::Auto => "confianza alta",
        ConfidenceBand::Confirm => "confianza media · confirmar",
        ConfidenceBand::Reject => "confianza baja · no aplicar",
    }
}

/// Fixed-order TLDR response (D18):
/// 1. headline (1 line) + optional action, 2. expandable steps/evidence,
/// 3. confidence + latency + cost + undo handle.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Tldr {
    pub headline: String,
    pub action: Option<String>,
    pub steps: Vec<String>,
    pub confidence: Option<f64>,
    pub confidence_band: Option<ConfidenceBand>,
    pub latency_ms: Option<u64>,
    pub cost_label: Option<String>,
    pub undo_receipt_id: Option<String>,
    pub rolled_back: bool,
}

fn stock_change(receipt: &Receipt) -> Option<(String, String)> {
    let change = receipt.changes.iter().find(|c| c.field == "stock")?;
    Some((change.before.clone(), change.after.clone()))
}

/// TLDR for an applied/dry-run receipt: headline shows the stock delta, action
/// offers undo (when applied and not rolled back), evidence lists events.
pub fn tldr_from_receipt(receipt: &Receipt) -> Tldr {
    let product = match &receipt.undo.action {
        UndoAction::AdjustStock { product_id, .. } => product_id.clone(),
    };
    let deltas: Vec<String> = receipt
        .changes
        .iter()
        .filter(|c| c.field == "stock")
        .map(|c| format!("{} → {}", c.before, c.after))
        .collect();
    let last_delta = stock_change(receipt).map(|(b, a)| format!("{b} → {a}"));
    let headline = if receipt.rolled_back {
        let first_before = receipt
            .changes
            .first()
            .filter(|c| c.field == "stock")
            .map(|c| c.before.clone())
            .unwrap_or_default();
        format!("Deshecho · stock {product}: volvió a {first_before}")
    } else if receipt.dry_run {
        match last_delta {
            Some(d) => format!("Simulación · stock {product}: {d}"),
            None => format!("Simulación · {product}"),
        }
    } else {
        match last_delta {
            Some(d) => format!("Stock {product}: {d}"),
            None => format!("Ajuste aplicado · {product}"),
        }
    };
    let action = if receipt.dry_run {
        Some("Confirmar para aplicar".into())
    } else if receipt.rolled_back {
        None
    } else {
        Some("Deshacer".into())
    };
    let mut steps = Vec::new();
    if !deltas.is_empty() {
        steps.push(format!("Cambios: {}", deltas.join(", ")));
    }
    for ev in &receipt.events {
        steps.push(format!("Evento {} · {}", ev.name, ev.subject));
    }
    steps.push(format!(
        "Recibo {} · actor {} · auditoría registrada",
        receipt.id, receipt.actor
    ));
    Tldr {
        headline,
        action,
        steps,
        confidence: None,
        confidence_band: None,
        latency_ms: Some(receipt.latency_ms),
        cost_label: Some("local · $0.00".into()),
        undo_receipt_id: (!receipt.rolled_back && !receipt.dry_run).then(|| receipt.id.clone()),
        rolled_back: receipt.rolled_back,
    }
}

/// TLDR for a queued task: one-line state + needs-decision action, evidence
/// (tracker id, estimate, split warning).
pub fn tldr_from_task(task: &Task) -> Tldr {
    let state_es = match task.state {
        TaskState::Working => "trabajando",
        TaskState::Checking => "verificando",
        TaskState::Ready => "lista",
        TaskState::NeedsDecision => "necesita tu decisión",
    };
    let headline = format!("{} · {}", task.title, state_es);
    let action = match task.state {
        TaskState::NeedsDecision => Some("Revisar y decidir".into()),
        TaskState::Ready => Some("Ver resultado".into()),
        _ => None,
    };
    let mut steps = vec![format!(
        "Tarea {} · estimado {} s",
        task.id, task.estimated_secs
    )];
    if let Some(br) = &task.br_id {
        steps.push(format!("Tracker: {br}"));
    }
    if let Some(w) = &task.split_warning {
        steps.push(format!("Aviso: {w}"));
    }
    Tldr {
        headline,
        action,
        steps,
        confidence: None,
        confidence_band: None,
        latency_ms: None,
        cost_label: Some("local · $0.00".into()),
        undo_receipt_id: None,
        rolled_back: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{new_id, Change, Event, EventPayload, TaskFacts, TaskKind, UndoHandle};
    use chrono::Utc;

    fn receipt(rolled_back: bool, dry_run: bool) -> Receipt {
        let now = Utc::now();
        let id = new_id("rcpt");
        Receipt {
            id: id.clone(),
            op_name: "inventory.adjust_stock".into(),
            idempotency_key: "k".into(),
            actor: "ana".into(),
            task_id: None,
            dry_run,
            applied_at: now,
            changes: vec![Change {
                field: "stock".into(),
                before: "10".into(),
                after: "15".into(),
            }],
            events: vec![Event {
                id: new_id("evt"),
                name: "inventory.stock_adjusted".into(),
                at: now,
                actor: "ana".into(),
                subject: "A1".into(),
                payload: EventPayload {
                    id: "mv-1".into(),
                    changed_fields: vec!["stock".into()],
                },
                receipt_id: id.clone(),
            }],
            undo: UndoHandle {
                receipt_id: id,
                action: UndoAction::AdjustStock {
                    product_id: "A1".into(),
                    kind: crate::core::MovementKind::Out,
                    qty: -5,
                },
            },
            rolled_back,
            rolled_back_at: rolled_back.then_some(now),
            latency_ms: 42,
        }
    }

    #[test]
    fn orb_states_follow_task_states_deterministically() {
        let w = orb_state_for_task(TaskState::Working, Some("apply-btn"));
        assert_eq!(
            (w.feeling, w.activity),
            (OrbFeel::Calm, OrbActivity::Working)
        );
        assert!(w.progress);
        assert_eq!(w.suggested_control.as_deref(), Some("apply-btn"));
        assert_eq!(w.message, "Trabajando");

        let c = orb_state_for_task(TaskState::Checking, None);
        assert_eq!(
            (c.feeling, c.activity),
            (OrbFeel::Curious, OrbActivity::Thinking)
        );
        assert!(c.progress);

        let r = orb_state_for_task(TaskState::Ready, None);
        assert_eq!(
            (r.feeling, r.activity),
            (OrbFeel::Delighted, OrbActivity::Idle)
        );
        assert!(!r.progress);

        let d = orb_state_for_task(TaskState::NeedsDecision, None);
        assert_eq!(
            (d.feeling, d.activity),
            (OrbFeel::Unsure, OrbActivity::Listening)
        );
        assert_eq!(d.message, "Necesita tu decisión");

        let idle = OrbState::idle();
        assert_eq!(
            (idle.feeling, idle.activity),
            (OrbFeel::Calm, OrbActivity::Idle)
        );
        assert!(!idle.progress);
    }

    #[test]
    fn tldr_for_applied_receipt_has_headline_action_latency_undo() {
        let r = receipt(false, false);
        let t = tldr_from_receipt(&r);
        assert_eq!(t.headline, "Stock A1: 10 → 15");
        assert_eq!(t.action.as_deref(), Some("Deshacer"));
        assert_eq!(t.undo_receipt_id.as_deref(), Some(r.id.as_str()));
        assert_eq!(t.latency_ms, Some(42));
        assert_eq!(t.cost_label.as_deref(), Some("local · $0.00"));
        assert!(t
            .steps
            .iter()
            .any(|s| s.contains("inventory.stock_adjusted")));
        assert!(t.steps.iter().any(|s| s.contains("auditoría")));
    }

    #[test]
    fn tldr_for_dry_run_and_rolled_back_receipts() {
        let dry = tldr_from_receipt(&receipt(false, true));
        assert!(dry.headline.starts_with("Simulación · stock A1: 10 → 15"));
        assert_eq!(dry.action.as_deref(), Some("Confirmar para aplicar"));
        assert!(dry.undo_receipt_id.is_none());

        let undone = tldr_from_receipt(&receipt(true, false));
        assert!(undone.headline.starts_with("Deshecho · stock A1"));
        assert!(undone.action.is_none());
        assert!(undone.undo_receipt_id.is_none());
        assert!(undone.rolled_back);
    }

    #[test]
    fn tldr_for_task_shows_state_and_split_warning() {
        let now = Utc::now();
        let task = Task {
            id: new_id("task"),
            title: "Borrar inventario".into(),
            kind: TaskKind::Planned,
            state: TaskState::NeedsDecision,
            estimated_secs: 4000,
            split_warning: Some("estimado 4000s excede 1800s".into()),
            br_id: Some("orbe-1".into()),
            facts: TaskFacts {
                requires_decision: true,
                ..TaskFacts::default()
            },
            created_at: now,
            updated_at: now,
        };
        let t = tldr_from_task(&task);
        assert_eq!(t.headline, "Borrar inventario · necesita tu decisión");
        assert_eq!(t.action.as_deref(), Some("Revisar y decidir"));
        assert!(t.steps.iter().any(|s| s.contains("orbe-1")));
        assert!(t.steps.iter().any(|s| s.contains("Aviso")));
    }

    #[test]
    fn confidence_labels_cover_bands() {
        assert!(confidence_label(ConfidenceBand::Auto).contains("alta"));
        assert!(confidence_label(ConfidenceBand::Confirm).contains("confirmar"));
        assert!(confidence_label(ConfidenceBand::Reject).contains("no aplicar"));
    }
}
