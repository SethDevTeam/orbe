//! Dirty-data detection use case (D16 / SPEC C23, V14).
//!
//! Read-only: it scans the product list and returns proposals. Nothing is
//! written or auto-corrected — a human confirms through normal module ops.

use super::inventory::FlowError;
use crate::core::{detect_anomalies, DetectOptions, Proposal};
use crate::gate::ProductRepo;

/// Run the deterministic detectors over the stored products.
pub async fn detect_dirty_data(
    repo: &dyn ProductRepo,
    opts: DetectOptions,
) -> Result<Vec<Proposal>, FlowError> {
    let products = repo.list().await?;
    Ok(detect_anomalies(&products, &opts))
}

#[cfg(all(test, feature = "server"))]
mod benchmarks {
    //! T43: dirty-data benchmark corpus + rules decision floor benchmark.
    use super::*;
    use crate::core::{
        route, AnomalyKind, AnswerValue, ConfidenceBand, DecisionRequest, Product, Question,
        Thresholds,
    };
    use crate::gate::surreal::seed;
    use crate::gate::{DecisionModel, RulesDecisionModel};
    use async_trait::async_trait;
    use chrono::Utc;
    use std::time::Instant;

    const CORPUS: &str = include_str!("../../../../database/seeds/dirty-benchmark.toon");

    fn kind_from(s: &str) -> AnomalyKind {
        match s {
            "duplicate-sku" => AnomalyKind::DuplicateSku,
            "near-duplicate" => AnomalyKind::NearDuplicate,
            "typo" => AnomalyKind::Typo,
            "mixed-units" => AnomalyKind::MixedUnits,
            "absurd-price" => AnomalyKind::AbsurdPrice,
            other => panic!("unknown kind {other}"),
        }
    }

    fn band_from(s: &str) -> ConfidenceBand {
        match s {
            "auto" => ConfidenceBand::Auto,
            "confirm" => ConfidenceBand::Confirm,
            "reject" => ConfidenceBand::Reject,
            other => panic!("unknown band {other}"),
        }
    }

    fn products_from(section: &seed::Section) -> Vec<Product> {
        let now = Utc::now();
        section
            .rows
            .iter()
            .map(|r| Product {
                id: r[0].clone(),
                sku: r[0].clone(),
                name: r[1].clone(),
                price_cents: r[2].parse().unwrap(),
                stock: r[3].parse().unwrap(),
                min_stock: r[4].parse().unwrap(),
                category: None,
                supplier: None,
                created_at: now,
                updated_at: now,
            })
            .collect()
    }

    struct FakeRepo(Vec<Product>);

    #[async_trait]
    impl ProductRepo for FakeRepo {
        async fn create(
            &self,
            _p: crate::core::NewProduct,
        ) -> Result<Product, crate::gate::RepoError> {
            unimplemented!()
        }
        async fn list(&self) -> Result<Vec<Product>, crate::gate::RepoError> {
            Ok(self.0.clone())
        }
        async fn get(&self, _id: &str) -> Result<Product, crate::gate::RepoError> {
            unimplemented!()
        }
        async fn update(
            &self,
            _id: &str,
            _patch: crate::core::NewProduct,
        ) -> Result<Product, crate::gate::RepoError> {
            unimplemented!()
        }
        async fn delete(&self, _id: &str) -> Result<(), crate::gate::RepoError> {
            unimplemented!()
        }
        async fn adjust_stock(
            &self,
            _id: &str,
            _k: crate::core::MovementKind,
            _q: i32,
            _r: &str,
        ) -> Result<(Product, crate::core::StockMovement), crate::gate::RepoError> {
            unimplemented!()
        }
    }

    #[tokio::test]
    async fn dirty_data_corpus_precision_recall_and_rules_benchmark() {
        let sections = seed::parse(CORPUS).unwrap();
        let products = products_from(
            sections
                .iter()
                .find(|s| s.table == "products")
                .expect("products section"),
        );
        let expected: Vec<(AnomalyKind, String)> = sections
            .iter()
            .find(|s| s.table == "expected")
            .unwrap()
            .rows
            .iter()
            .map(|r| (kind_from(&r[0]), r[1].clone()))
            .collect();

        let start = Instant::now();
        let proposals = detect_dirty_data(&FakeRepo(products), DetectOptions::default())
            .await
            .unwrap();
        let elapsed_us = start.elapsed().as_micros();

        let matched = |p: &Proposal, (kind, subject): &(AnomalyKind, String)| {
            p.kind == *kind && p.subject_ids.iter().any(|s| s == subject)
        };
        let hits = expected
            .iter()
            .filter(|e| proposals.iter().any(|p| matched(p, e)))
            .count();
        let recall = hits as f64 / expected.len() as f64;
        let extras = proposals
            .iter()
            .filter(|p| !expected.iter().any(|e| matched(p, e)))
            .count();
        let precision = (proposals.len() - extras) as f64 / proposals.len().max(1) as f64;

        assert!(proposals.iter().all(|p| !p.auto_applied), "V14: never auto");
        assert!(
            recall >= 1.0,
            "recall {recall} (hits {hits}/{})",
            expected.len()
        );
        assert!(
            precision >= 0.9,
            "precision {precision} (extras {extras}/{}): {proposals:#?}",
            proposals.len()
        );
        eprintln!(
            "dirty benchmark: recall={recall:.2} precision={precision:.2} proposals={} time={elapsed_us}us",
            proposals.len()
        );

        // Rules decision floor benchmark over the corpus' labelled prompts.
        let rules = RulesDecisionModel::new();
        let cases = sections
            .iter()
            .find(|s| s.table == "decision_cases")
            .unwrap();
        let thresholds = Thresholds::default();
        let started = Instant::now();
        let mut correct = 0;
        for row in &cases.rows {
            let options: Vec<String> = row[1].split('|').map(String::from).collect();
            let expected_choice = row[2].clone();
            let expected_band = band_from(&row[3]);
            let q = Question::Choice {
                id: "intent".into(),
                prompt: row[0].clone(),
                options,
            };
            let response = rules
                .decide(DecisionRequest {
                    questions: vec![q.clone()],
                    context: None,
                    max_latency_ms: None,
                })
                .await
                .unwrap();
            let routed = route(&response, &[q], &thresholds);
            let got_band = routed[0].band;
            let got_choice = match routed[0].answer.as_ref() {
                Some(AnswerValue::Choice { choice, .. }) => choice.clone(),
                _ => String::new(),
            };
            if got_band == expected_band && got_choice == expected_choice {
                correct += 1;
            }
        }
        let accuracy = correct as f64 / cases.rows.len() as f64;
        assert_eq!(accuracy, 1.0, "rules accuracy {accuracy}");
        eprintln!(
            "rules decision benchmark: accuracy={accuracy:.2} cases={} time={}us",
            cases.rows.len(),
            started.elapsed().as_micros()
        );
    }
}
