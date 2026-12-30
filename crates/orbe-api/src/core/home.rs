//! Mission-control home: attention list + decision packages + decision memory
//! (T45, D18/D19). Pure types and deterministic ordering.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{new_id, Product, Proposal, Task, TaskState};

/// What needs the user's attention, most urgent first.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum AttentionKind {
    /// Product at or below `min_stock`.
    LowStock,
    /// Dirty-data proposal waiting for a human decision (never auto-applied).
    DirtyData,
    /// Harness task waiting for the user's decision.
    TaskDecision,
}

impl AttentionKind {
    pub fn label(self) -> &'static str {
        match self {
            AttentionKind::LowStock => "Stock bajo",
            AttentionKind::DirtyData => "Dato sucio propuesto",
            AttentionKind::TaskDecision => "Necesita tu decisión",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttentionItem {
    pub id: String,
    pub kind: AttentionKind,
    /// Subject id (product id, proposal id, task id).
    pub subject: String,
    pub summary: String,
    /// 1 = most urgent.
    pub severity: u8,
}

/// One option inside a decision package: impact, evidence, risk.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionOption {
    pub key: String,
    pub label: String,
    pub impact: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(default)]
    pub risk: String,
}

/// "Needs your decision" package: question, options with evidence, a
/// recommendation and risk (UX.md §10).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionPackage {
    pub id: String,
    pub question: String,
    pub options: Vec<DecisionOption>,
    /// Recommended option `key`, if any.
    pub recommendation: Option<String>,
    pub risk: String,
    pub status: DecisionStatus,
    pub resolved_choice: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionStatus {
    Pending,
    Approved,
    Rejected,
    Deferred,
}

/// Stored decision (memory): every resolution keeps question + choice + actor.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionMemoryEntry {
    pub id: String,
    pub package_id: String,
    pub question: String,
    pub choice: Option<String>,
    pub status: DecisionStatus,
    pub actor: String,
    pub decided_at: DateTime<Utc>,
}

/// Request to create a package.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewDecisionPackage {
    pub question: String,
    pub options: Vec<DecisionOption>,
    #[serde(default)]
    pub recommendation: Option<String>,
    #[serde(default)]
    pub risk: String,
}

impl NewDecisionPackage {
    pub fn validate(&self) -> Result<(), String> {
        if self.question.trim().is_empty() {
            return Err("question must not be empty".into());
        }
        if self.options.len() < 2 {
            return Err("a decision package needs at least two options".into());
        }
        for (i, o) in self.options.iter().enumerate() {
            if o.key.trim().is_empty() || o.label.trim().is_empty() {
                return Err("option key and label must not be empty".into());
            }
            if self.options[i + 1..].iter().any(|b| b.key == o.key) {
                return Err(format!("duplicate option key `{}`", o.key));
            }
        }
        if let Some(rec) = &self.recommendation {
            if !self.options.iter().any(|o| &o.key == rec) {
                return Err(format!("recommendation `{rec}` is not an option"));
            }
        }
        Ok(())
    }
}

/// Resolution request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResolveDecision {
    pub status: DecisionStatus,
    /// Chosen option key; required for `approved`.
    #[serde(default)]
    pub choice: Option<String>,
    pub actor: String,
}

/// Approve/reject/defer a pending package. Returns the memory entry to store.
pub fn resolve_package(
    pkg: &mut DecisionPackage,
    req: &ResolveDecision,
    now: DateTime<Utc>,
) -> Result<DecisionMemoryEntry, String> {
    if pkg.status != DecisionStatus::Pending {
        return Err("package already resolved".into());
    }
    if req.actor.trim().is_empty() {
        return Err("actor must not be empty".into());
    }
    match req.status {
        DecisionStatus::Pending => {
            return Err("status must be approved, rejected or deferred".into())
        }
        DecisionStatus::Approved => {
            let choice = req.choice.as_deref().ok_or("approved requires a choice")?;
            if !pkg.options.iter().any(|o| o.key == choice) {
                return Err(format!("choice `{choice}` is not an option"));
            }
        }
        DecisionStatus::Rejected | DecisionStatus::Deferred => {
            if req.choice.is_some() {
                return Err("only an approved decision carries a choice".into());
            }
        }
    }
    pkg.status = req.status;
    pkg.resolved_choice = req.choice.clone();
    pkg.resolved_at = Some(now);
    Ok(DecisionMemoryEntry {
        id: new_id("dec"),
        package_id: pkg.id.clone(),
        question: pkg.question.clone(),
        choice: req.choice.clone(),
        status: req.status,
        actor: req.actor.clone(),
        decided_at: now,
    })
}

/// Deterministic attention list: low stock → dirty proposals → needing-decision
/// tasks, each sorted by severity then subject.
pub fn build_attention(
    products: &[Product],
    proposals: &[Proposal],
    tasks: &[Task],
) -> Vec<AttentionItem> {
    let mut items = Vec::new();
    for p in products.iter().filter(|p| p.is_low_stock()) {
        items.push(AttentionItem {
            id: new_id("att"),
            kind: AttentionKind::LowStock,
            subject: p.id.clone(),
            summary: format!("{} · stock {} <= min {}", p.name, p.stock, p.min_stock),
            severity: 1,
        });
    }
    for pr in proposals {
        items.push(AttentionItem {
            id: new_id("att"),
            kind: AttentionKind::DirtyData,
            subject: pr.id.clone(),
            summary: pr.summary.clone(),
            severity: if pr.confidence >= 0.9 { 2 } else { 3 },
        });
    }
    for t in tasks.iter().filter(|t| t.state == TaskState::NeedsDecision) {
        items.push(AttentionItem {
            id: new_id("att"),
            kind: AttentionKind::TaskDecision,
            subject: t.id.clone(),
            summary: t.title.clone(),
            severity: 1,
        });
    }
    items.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then(a.kind.cmp(&b.kind))
            .then(a.subject.cmp(&b.subject))
    });
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{TaskFacts, TaskKind};

    fn p(id: &str, stock: i32, min: i32) -> Product {
        let now = Utc::now();
        Product {
            id: id.into(),
            sku: id.into(),
            name: "Widget".into(),
            price_cents: 100,
            stock,
            min_stock: min,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn option(key: &str) -> DecisionOption {
        DecisionOption {
            key: key.into(),
            label: key.into(),
            impact: "impact".into(),
            evidence: vec!["evidence".into()],
            risk: "low".into(),
        }
    }

    fn package() -> DecisionPackage {
        let now = Utc::now();
        DecisionPackage {
            id: new_id("pkg"),
            question: "¿Unificar productos?".into(),
            options: vec![option("unify"), option("keep")],
            recommendation: Some("unify".into()),
            risk: "bajo".into(),
            status: DecisionStatus::Pending,
            resolved_choice: None,
            resolved_at: None,
            created_at: now,
        }
    }

    #[test]
    fn validates_new_package() {
        assert!(NewDecisionPackage {
            question: "¿?".into(),
            options: vec![option("a"), option("b")],
            recommendation: Some("a".into()),
            risk: String::new(),
        }
        .validate()
        .is_ok());
        assert!(NewDecisionPackage {
            question: " ".into(),
            options: vec![option("a"), option("b")],
            recommendation: None,
            risk: String::new(),
        }
        .validate()
        .is_err());
        assert!(NewDecisionPackage {
            question: "¿?".into(),
            options: vec![option("a")],
            recommendation: None,
            risk: String::new(),
        }
        .validate()
        .is_err());
        assert!(NewDecisionPackage {
            question: "¿?".into(),
            options: vec![option("a"), option("a")],
            recommendation: None,
            risk: String::new(),
        }
        .validate()
        .is_err());
        assert!(NewDecisionPackage {
            question: "¿?".into(),
            options: vec![option("a"), option("b")],
            recommendation: Some("z".into()),
            risk: String::new(),
        }
        .validate()
        .is_err());
    }

    #[test]
    fn resolves_package_and_records_memory() {
        let now = Utc::now();
        let mut pkg = package();
        let entry = resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Approved,
                choice: Some("unify".into()),
                actor: "ana".into(),
            },
            now,
        )
        .unwrap();
        assert_eq!(pkg.status, DecisionStatus::Approved);
        assert_eq!(pkg.resolved_choice.as_deref(), Some("unify"));
        assert_eq!(entry.question, "¿Unificar productos?");
        assert_eq!(entry.choice.as_deref(), Some("unify"));
        assert_eq!(entry.actor, "ana");

        // Second resolution is rejected (idempotence guard is explicit).
        assert!(resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Deferred,
                choice: None,
                actor: "ana".into()
            },
            now,
        )
        .is_err());
    }

    #[test]
    fn resolve_validation_rules() {
        let now = Utc::now();
        let mut pkg = package();
        assert!(resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Pending,
                choice: None,
                actor: "ana".into()
            },
            now
        )
        .is_err());
        assert!(resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Approved,
                choice: None,
                actor: "ana".into()
            },
            now
        )
        .is_err());
        assert!(resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Approved,
                choice: Some("nope".into()),
                actor: "ana".into()
            },
            now
        )
        .is_err());
        assert!(resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Rejected,
                choice: Some("unify".into()),
                actor: "ana".into()
            },
            now
        )
        .is_err());
        assert!(resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Deferred,
                choice: None,
                actor: " ".into()
            },
            now
        )
        .is_err());
        assert_eq!(
            pkg.status,
            DecisionStatus::Pending,
            "failed resolves mutate nothing"
        );

        let entry = resolve_package(
            &mut pkg,
            &ResolveDecision {
                status: DecisionStatus::Deferred,
                choice: None,
                actor: "luis".into(),
            },
            now,
        )
        .unwrap();
        assert_eq!(entry.status, DecisionStatus::Deferred);
        assert!(entry.choice.is_none());
    }

    #[test]
    fn attention_orders_low_stock_then_tasks_then_proposals() {
        let now = Utc::now();
        let products = vec![p("A", 3, 5), p("B", 50, 5)];
        let proposals = vec![Proposal {
            id: "prop-1".into(),
            kind: crate::core::AnomalyKind::Typo,
            subject_ids: vec!["A".into(), "B".into()],
            summary: "Posible errata".into(),
            evidence: vec![],
            suggested_action: None,
            confidence: 0.8,
            provenance: vec![],
            auto_applied: false,
        }];
        let task = Task {
            id: "task-1".into(),
            title: "Borrar todo".into(),
            kind: TaskKind::Simple,
            state: TaskState::NeedsDecision,
            estimated_secs: 1,
            split_warning: None,
            br_id: None,
            facts: TaskFacts::default(),
            created_at: now,
            updated_at: now,
        };
        let items = build_attention(&products, &proposals, std::slice::from_ref(&task));
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].kind, AttentionKind::LowStock);
        assert_eq!(items[0].subject, "A");
        assert_eq!(items[1].kind, AttentionKind::TaskDecision);
        assert_eq!(items[2].kind, AttentionKind::DirtyData);
        assert_eq!(items[2].severity, 3);
    }
}
