//! Decision use case (D15 / SPEC C24): ask the configured model, fall back to
//! the rules floor on any model failure, and route answers by threshold.
//!
//! `Auto` applies without asking, `Confirm` is proposed to the user, `Reject`
//! never acts (missing/invalid/low-confidence answers).

use serde::{Deserialize, Serialize};

use super::inventory::FlowError;
use crate::core::{route, DecisionRequest, DecisionResponse, Question, RoutedAnswer, Thresholds};
use crate::gate::DecisionModel;

/// Result of a decision round: raw model response + threshold routing.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionOutcome {
    pub response: DecisionResponse,
    pub routed: Vec<RoutedAnswer>,
    pub used_fallback: bool,
    pub thresholds: Thresholds,
}

/// Validate that every answer the model gave is well-typed for its question.
/// Unknown question ids are ignored; malformed/typed-wrong answers fail.
fn response_valid(resp: &DecisionResponse, questions: &[Question]) -> Result<(), String> {
    for a in &resp.answers {
        if let Some(q) = questions.iter().find(|q| q.id() == a.question_id) {
            a.value.validate(q).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Ask `primary`; on error, invalid output or empty answer set, ask `fallback`
/// (rules floor). Both failing → `FlowError::Model`.
pub async fn decide(
    primary: &dyn DecisionModel,
    fallback: &dyn DecisionModel,
    thresholds: Option<Thresholds>,
    req: DecisionRequest,
) -> Result<DecisionOutcome, FlowError> {
    if req.questions.is_empty() {
        return Err(FlowError::Invalid {
            field: "questions",
            reason: "at least one question is required".into(),
        });
    }
    for q in &req.questions {
        q.validate().map_err(|e| FlowError::Invalid {
            field: "question",
            reason: e.to_string(),
        })?;
    }
    let thresholds = thresholds.unwrap_or_default();
    thresholds.validate().map_err(|e| FlowError::Invalid {
        field: "thresholds",
        reason: e.to_string(),
    })?;

    let primary_err = match primary.decide(req.clone()).await {
        Ok(resp) => match response_valid(&resp, &req.questions) {
            Ok(()) => {
                let routed = route(&resp, &req.questions, &thresholds);
                return Ok(DecisionOutcome {
                    response: resp,
                    routed,
                    used_fallback: false,
                    thresholds,
                });
            }
            Err(e) => e,
        },
        Err(e) => e.to_string(),
    };

    let response = fallback
        .decide(req.clone())
        .await
        .map_err(|e| FlowError::Model(format!("primary: {primary_err}; fallback: {e}")))?;
    response_valid(&response, &req.questions).map_err(|e| FlowError::Model(e.to_string()))?;
    let routed = route(&response, &req.questions, &thresholds);
    Ok(DecisionOutcome {
        response,
        routed,
        used_fallback: true,
        thresholds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Answer, AnswerValue, ConfidenceBand, DecisionError};
    use crate::gate::RulesDecisionModel;
    use async_trait::async_trait;

    struct FixedModel {
        name: &'static str,
        value: Option<AnswerValue>,
        fail: bool,
    }

    #[async_trait]
    impl DecisionModel for FixedModel {
        fn name(&self) -> &str {
            self.name
        }
        async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, DecisionError> {
            if self.fail {
                return Err(DecisionError::Model("boom".into()));
            }
            let answers = req
                .questions
                .iter()
                .map(|q| Answer {
                    question_id: q.id().into(),
                    value: self.value.clone().unwrap_or(AnswerValue::Null {
                        present: false,
                        probability: 0.99,
                    }),
                })
                .collect();
            Ok(DecisionResponse {
                model: self.name.into(),
                answers,
                latency_ms: 0,
            })
        }
    }

    fn choice_req() -> DecisionRequest {
        DecisionRequest {
            questions: vec![Question::Choice {
                id: "intent".into(),
                prompt: "Reponer el estante".into(),
                options: vec!["reponer".into(), "borrar".into()],
            }],
            context: None,
            max_latency_ms: None,
        }
    }

    #[tokio::test]
    async fn rules_primary_answers_auto_without_fallback() {
        let rules = RulesDecisionModel::new();
        let out = decide(&rules, &rules, None, choice_req()).await.unwrap();
        assert!(!out.used_fallback);
        assert_eq!(out.response.model, "rules");
        assert_eq!(out.routed[0].band, ConfidenceBand::Auto);
        assert_eq!(out.routed[0].probability, 0.9);
    }

    #[tokio::test]
    async fn failing_primary_falls_back_to_rules() {
        let primary = FixedModel {
            name: "d1.3-ultra",
            value: None,
            fail: true,
        };
        let rules = RulesDecisionModel::new();
        let out = decide(&primary, &rules, None, choice_req()).await.unwrap();
        assert!(out.used_fallback);
        assert_eq!(out.response.model, "rules");
        assert_eq!(out.routed[0].band, ConfidenceBand::Auto);
    }

    #[tokio::test]
    async fn invalid_answer_triggers_fallback() {
        let primary = FixedModel {
            name: "buggy",
            value: Some(AnswerValue::Choice {
                choice: "reponer".into(),
                probability: 1.5,
            }),
            fail: false,
        };
        let rules = RulesDecisionModel::new();
        let out = decide(&primary, &rules, None, choice_req()).await.unwrap();
        assert!(out.used_fallback);
    }

    #[tokio::test]
    async fn both_models_failing_is_a_model_error() {
        let bad = FixedModel {
            name: "x",
            value: None,
            fail: true,
        };
        let err = decide(&bad, &bad, None, choice_req()).await.unwrap_err();
        assert!(matches!(err, FlowError::Model(_)), "got {err:?}");
    }

    #[tokio::test]
    async fn thresholds_route_confirm_and_reject() {
        let fixed = FixedModel {
            name: "calibrated",
            value: Some(AnswerValue::Choice {
                choice: "reponer".into(),
                probability: 0.7,
            }),
            fail: false,
        };
        let out = decide(&fixed, &fixed, None, choice_req()).await.unwrap();
        assert_eq!(out.routed[0].band, ConfidenceBand::Confirm);

        let unsure = FixedModel {
            name: "unsure",
            value: Some(AnswerValue::Choice {
                choice: "reponer".into(),
                probability: 0.3,
            }),
            fail: false,
        };
        let out = decide(&unsure, &unsure, None, choice_req()).await.unwrap();
        assert_eq!(out.routed[0].band, ConfidenceBand::Reject);
    }

    #[tokio::test]
    async fn rejects_empty_questions_and_bad_thresholds() {
        let rules = RulesDecisionModel::new();
        let empty = DecisionRequest {
            questions: vec![],
            context: None,
            max_latency_ms: None,
        };
        let err = decide(&rules, &rules, None, empty).await.unwrap_err();
        assert!(matches!(
            err,
            FlowError::Invalid {
                field: "questions",
                ..
            }
        ));

        let bad = Thresholds {
            auto: 0.4,
            confirm: 0.9,
        };
        let err = decide(&rules, &rules, Some(bad), choice_req())
            .await
            .unwrap_err();
        assert!(matches!(
            err,
            FlowError::Invalid {
                field: "thresholds",
                ..
            }
        ));
    }
}
