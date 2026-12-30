//! Proactive help use case: detect patterns, ask the decision model which
//! help question is most useful now, and build a ≤3-option ordered prompt.
//! Answering records the choice in decision memory.

use serde::{Deserialize, Serialize};

use super::decision::decide;
use super::inventory::FlowError;
use crate::core::new_id;
use crate::core::{
    build_prompt, candidates, detect_anomalies, detect_patterns, ConfidenceBand,
    DecisionMemoryEntry, DecisionPackage, DecisionRequest, DecisionStatus, DetectOptions,
    HelpPattern, HelpPrompt, Question, TaskState, Thresholds,
};
use crate::gate::{Clock, DecisionModel, HarnessStore, ProductRepo};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct HelpSuggestRequest {
    #[serde(default = "default_route")]
    pub route: String,
    #[serde(default)]
    pub context: Option<crate::core::AppContext>,
}

fn default_route() -> String {
    "/inventory".into()
}

/// Evaluate patterns and let the decision model choose ONE help question.
/// Returns `None` when no pattern matches, the model declines (`none`), or the
/// app is far from the known screens.
pub async fn suggest_help(
    products: &dyn ProductRepo,
    store: &dyn HarnessStore,
    primary: &dyn DecisionModel,
    fallback: &dyn DecisionModel,
    req: HelpSuggestRequest,
) -> Result<Option<HelpPrompt>, FlowError> {
    let list = products.list().await?;
    let dirty = detect_anomalies(&list, &DetectOptions::default()).len();
    let tasks = store.list_tasks().await?;
    let needing = tasks
        .iter()
        .filter(|t| t.state == TaskState::NeedsDecision)
        .count();
    let patterns = detect_patterns(&req.route, &list, dirty, needing);
    if patterns.is_empty() {
        return Ok(None);
    }
    let cands = candidates(&patterns);
    if cands.is_empty() {
        return Ok(None);
    }
    // Ask the model which candidate question helps most (or none).
    let mut options: Vec<String> = cands.iter().map(|c| c.key.clone()).collect();
    options.push("ninguna_pregunta".into());
    let choice = Question::Choice {
        id: "help_question".into(),
        prompt: format!(
            "App state: {} products, {} low stock, {} dirty-data proposals, {} tasks needing a decision, route {}. \
             Which one short proactive help question is most useful right now, or none if it would be noise?",
            list.len(),
            list.iter().filter(|p| p.is_low_stock()).count(),
            dirty,
            needing,
            req.route
        ),
        options,
    };
    let outcome = decide(
        primary,
        fallback,
        Some(Thresholds::default()),
        DecisionRequest {
            questions: vec![choice],
            context: req.context,
            max_latency_ms: None,
        },
    )
    .await?;
    let routed = &outcome.routed[0];
    let model = outcome.response.model.clone();
    // Explicit decline from a confident model.
    if let Some(crate::core::AnswerValue::Choice { choice, .. }) = &routed.answer {
        if choice == "ninguna_pregunta" && routed.band != ConfidenceBand::Reject {
            return Ok(None);
        }
        if let Some(t) = cands.iter().find(|c| &c.key == choice) {
            return Ok(Some(build_prompt(t, routed.probability, &model)));
        }
    }
    // Rules floor / rejected answer: still help when the pattern is clear, but
    // mark lower confidence so the UI knows it is a nudge and not a command.
    if outcome.used_fallback || routed.band == ConfidenceBand::Reject {
        let top = cands
            .iter()
            .find(|c| c.pattern == patterns[0])
            .unwrap_or(&cands[0]);
        return Ok(Some(build_prompt(top, 0.6, &model)));
    }
    Ok(None)
}

/// Record the user's answer to a help prompt in decision memory.
pub async fn answer_help(
    store: &dyn HarnessStore,
    clock: &dyn Clock,
    prompt: &HelpPrompt,
    choice: &str,
    actor: &str,
) -> Result<DecisionMemoryEntry, FlowError> {
    if !prompt.options.iter().any(|o| o.key == choice) {
        return Err(FlowError::Invalid {
            field: "choice",
            reason: format!("`{choice}` is not an option of {}", prompt.id),
        });
    }
    let entry = DecisionMemoryEntry {
        id: new_id("dec"),
        package_id: prompt.id.clone(),
        question: prompt.question.clone(),
        choice: Some(choice.to_string()),
        status: DecisionStatus::Approved,
        actor: actor.to_string(),
        decided_at: clock.now(),
    };
    store.append_decision(&entry).await?;
    // Also persist a resolved package row so the Home memory stays coherent.
    let now = clock.now();
    let pkg = DecisionPackage {
        id: prompt.id.clone(),
        question: prompt.question.clone(),
        options: prompt
            .options
            .iter()
            .map(|o| crate::core::DecisionOption {
                key: o.key.clone(),
                label: o.label.clone(),
                impact: o.detail.clone(),
                evidence: vec![],
                risk: String::new(),
            })
            .collect(),
        recommendation: None,
        risk: String::new(),
        status: DecisionStatus::Approved,
        resolved_choice: Some(choice.to_string()),
        resolved_at: Some(now),
        created_at: now,
    };
    store.save_package(&pkg).await?;
    Ok(entry)
}

/// Expose the pattern for UI labelling.
pub fn prompt_pattern(p: &HelpPrompt) -> HelpPattern {
    p.pattern
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Product;
    use crate::gate::memory::MemoryHarnessStore;
    use crate::gate::{RepoError, RulesDecisionModel, SystemClock};
    use async_trait::async_trait;
    use chrono::Utc;

    struct FakeRepo(Vec<Product>);

    #[async_trait]
    impl ProductRepo for FakeRepo {
        async fn create(&self, _p: crate::core::NewProduct) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn list(&self) -> Result<Vec<Product>, RepoError> {
            Ok(self.0.clone())
        }
        async fn get(&self, _id: &str) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn update(
            &self,
            _i: &str,
            _p: crate::core::NewProduct,
        ) -> Result<Product, RepoError> {
            unimplemented!()
        }
        async fn delete(&self, _id: &str) -> Result<(), RepoError> {
            unimplemented!()
        }
        async fn adjust_stock(
            &self,
            _id: &str,
            _k: crate::core::MovementKind,
            _q: i32,
            _r: &str,
        ) -> Result<(Product, crate::core::StockMovement), RepoError> {
            unimplemented!()
        }
    }

    fn product(id: &str, stock: i32, min: i32) -> Product {
        let now = Utc::now();
        Product {
            id: id.into(),
            sku: id.into(),
            name: "Jabon".into(),
            price_cents: 100,
            stock,
            min_stock: min,
            category: None,
            supplier: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn suggests_ordered_help_on_low_stock_and_answers_to_memory() {
        let repo = FakeRepo(vec![product("A1", 2, 5)]);
        let store = MemoryHarnessStore::default();
        let rules = RulesDecisionModel::new();
        let prompt = suggest_help(
            &repo,
            &store,
            &rules,
            &rules,
            HelpSuggestRequest {
                route: "/inventory".into(),
                context: None,
            },
        )
        .await
        .unwrap()
        .expect("low stock triggers a help question");
        assert_eq!(prompt.pattern, HelpPattern::LowStock);
        assert!(prompt.options.len() <= 3);
        assert_eq!(prompt.options[0].tone, crate::core::HelpTone::Negative);
        assert_eq!(
            prompt.options.last().unwrap().tone,
            crate::core::HelpTone::Positive
        );

        let clock = SystemClock;
        let key = prompt.options[0].key.clone();
        let entry = answer_help(&store, &clock, &prompt, &key, "ui")
            .await
            .unwrap();
        assert_eq!(entry.choice.as_deref(), Some(key.as_str()));
        assert_eq!(store.list_decisions().await.unwrap().len(), 1);
        assert_eq!(store.list_packages().await.unwrap().len(), 1);

        let err = answer_help(&store, &clock, &prompt, "nope", "ui")
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            FlowError::Invalid {
                field: "choice",
                ..
            }
        ));
    }

    #[tokio::test]
    async fn no_pattern_means_no_help() {
        let repo = FakeRepo(vec![product("A1", 10, 2)]);
        let store = MemoryHarnessStore::default();
        let rules = RulesDecisionModel::new();
        let out = suggest_help(
            &repo,
            &store,
            &rules,
            &rules,
            HelpSuggestRequest {
                route: "/inventory".into(),
                context: None,
            },
        )
        .await
        .unwrap();
        assert!(out.is_none());
        let out = suggest_help(
            &repo,
            &store,
            &rules,
            &rules,
            HelpSuggestRequest {
                route: "/login".into(),
                context: None,
            },
        )
        .await
        .unwrap();
        assert!(out.is_none());
    }
}
