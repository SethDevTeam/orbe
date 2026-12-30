//! Rules decision model — the floor (D15 / SPEC C24).
//!
//! Deterministic, offline, zero-cost. Answers each typed question from the
//! prompt/options and reports honest probabilities: a clear keyword match is
//! 0.9 (auto), an ambiguous or absent signal stays below the confirm threshold
//! so the harness asks or rejects instead of guessing.

use async_trait::async_trait;

use super::ports::DecisionModel;
use crate::core::{
    Answer, AnswerValue, DecisionError, DecisionRequest, DecisionResponse, Question,
};

/// Keyword-match confidence of the rules floor.
const MATCH_PROB: f64 = 0.9;
/// Mid-range fallback confidence (below the confirm threshold).
const LOW_PROB: f64 = 0.1;
/// Unscored/ambiguous confidence.
const UNSURE_PROB: f64 = 0.5;

#[derive(Clone, Default)]
pub struct RulesDecisionModel {
    /// Exact per-question answers (deterministic overrides for evals/tests).
    overrides: Vec<(String, AnswerValue)>,
}

impl RulesDecisionModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_overrides(mut self, overrides: Vec<(String, AnswerValue)>) -> Self {
        self.overrides = overrides;
        self
    }

    fn answer(&self, q: &Question) -> Result<AnswerValue, DecisionError> {
        if let Some((_, v)) = self.overrides.iter().find(|(id, _)| id == q.id()) {
            return Ok(v.clone());
        }
        match q {
            Question::Null { .. } => Ok(AnswerValue::Null {
                present: false,
                probability: MATCH_PROB,
            }),
            Question::Choice {
                prompt, options, ..
            } => Ok(choice_answer(prompt, options)),
            Question::Score { min, max, .. } => Ok(AnswerValue::Score {
                value: (min + max) / 2.0,
                probability: UNSURE_PROB,
            }),
            Question::Text { prompt, .. } => Ok(AnswerValue::Text {
                value: quoted(prompt).unwrap_or_default().to_string(),
                probability: if quoted(prompt).is_some() {
                    MATCH_PROB
                } else {
                    LOW_PROB
                },
            }),
            Question::Date { prompt, .. } => match iso_date(prompt) {
                Some(d) => Ok(AnswerValue::Date {
                    value: d,
                    probability: MATCH_PROB,
                }),
                None => Ok(AnswerValue::Date {
                    value: String::new(),
                    probability: LOW_PROB,
                }),
            },
            Question::Span { prompt, text, .. } => {
                let target = quoted(prompt);
                let hay = text.clone().or_else(|| quoted(prompt).map(String::from));
                match (target, hay) {
                    (Some(t), Some(h)) if !t.is_empty() => match h.find(t) {
                        Some(start) => Ok(AnswerValue::Span {
                            start,
                            end: start + t.len(),
                            probability: MATCH_PROB,
                        }),
                        None => Ok(AnswerValue::Span {
                            start: 0,
                            end: 0,
                            probability: LOW_PROB,
                        }),
                    },
                    _ => Ok(AnswerValue::Span {
                        start: 0,
                        end: 0,
                        probability: LOW_PROB,
                    }),
                }
            }
            Question::Box { .. } => Ok(AnswerValue::Box {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
                probability: LOW_PROB,
            }),
        }
    }
}

fn choice_answer(prompt: &str, options: &[String]) -> AnswerValue {
    if options.len() == 1 {
        return AnswerValue::Choice {
            choice: options[0].clone(),
            probability: 1.0,
        };
    }
    let p = prompt.to_lowercase();
    let hits: Vec<&String> = options
        .iter()
        .filter(|o| p.contains(&o.to_lowercase()))
        .collect();
    if hits.len() == 1 {
        AnswerValue::Choice {
            choice: hits[0].clone(),
            probability: MATCH_PROB,
        }
    } else {
        // Ambiguous (0 or 2+ keywords present): report the uniform chance of
        // the first option — low confidence, harness must confirm or reject.
        AnswerValue::Choice {
            choice: options[0].clone(),
            probability: 1.0 / options.len() as f64,
        }
    }
}

/// First `"..."` or `'...'` segment in the prompt.
fn quoted(s: &str) -> Option<&str> {
    for quote in ['"', '\''] {
        let start = s.find(quote)?;
        let rest = &s[start + 1..];
        if let Some(len) = rest.find(quote) {
            return Some(&rest[..len]);
        }
    }
    None
}

/// First `YYYY-MM-DD` token in the prompt.
fn iso_date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if b.len() < 10 {
        return None;
    }
    for i in 0..=b.len() - 10 {
        let w = &s[i..i + 10];
        let ok = w.chars().enumerate().all(|(j, c)| match j {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        });
        if ok {
            return Some(w.to_string());
        }
    }
    None
}

#[async_trait]
impl DecisionModel for RulesDecisionModel {
    fn name(&self) -> &str {
        "rules"
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, DecisionError> {
        for q in &req.questions {
            q.validate()?;
        }
        let mut answers = Vec::with_capacity(req.questions.len());
        for q in &req.questions {
            let value = self.answer(q)?;
            value.validate(q)?;
            answers.push(Answer {
                question_id: q.id().to_string(),
                value,
            });
        }
        Ok(DecisionResponse {
            model: self.name().to_string(),
            answers,
            latency_ms: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(q: Question) -> DecisionRequest {
        DecisionRequest {
            questions: vec![q],
            context: None,
            max_latency_ms: None,
        }
    }

    fn choice(prompt: &str, options: &[&str]) -> Question {
        Question::Choice {
            id: "q".into(),
            prompt: prompt.into(),
            options: options.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[tokio::test]
    async fn choice_single_keyword_match_is_confident() {
        let m = RulesDecisionModel::new();
        let out = m
            .decide(req(choice("Reponer el estante", &["reponer", "borrar"])))
            .await
            .unwrap();
        assert_eq!(out.model, "rules");
        assert_eq!(
            out.answers[0].value,
            AnswerValue::Choice {
                choice: "reponer".into(),
                probability: 0.9
            }
        );
    }

    #[tokio::test]
    async fn choice_ambiguous_reports_uniform_low_confidence() {
        let m = RulesDecisionModel::new();
        let out = m
            .decide(req(choice("¿Reponer o borrar?", &["reponer", "borrar"])))
            .await
            .unwrap();
        let p = out.answers[0].value.probability();
        assert!((p - 0.5).abs() < 1e-9);
        assert!(p < crate::core::DEFAULT_CONFIRM_THRESHOLD);
    }

    #[tokio::test]
    async fn overrides_win_over_heuristics() {
        let m = RulesDecisionModel::new().with_overrides(vec![(
            "q".into(),
            AnswerValue::Choice {
                choice: "borrar".into(),
                probability: 0.99,
            },
        )]);
        let out = m
            .decide(req(choice("reponer", &["reponer", "borrar"])))
            .await
            .unwrap();
        assert_eq!(
            out.answers[0].value,
            AnswerValue::Choice {
                choice: "borrar".into(),
                probability: 0.99
            }
        );
    }

    #[tokio::test]
    async fn extracts_quoted_text_iso_date_and_span() {
        let m = RulesDecisionModel::new();
        let out = m
            .decide(DecisionRequest {
                questions: vec![
                    Question::Text {
                        id: "name".into(),
                        prompt: "El producto es \"Arroz Diana\"".into(),
                    },
                    Question::Date {
                        id: "when".into(),
                        prompt: "vence el 2026-12-31".into(),
                    },
                    Question::Span {
                        id: "where".into(),
                        prompt: "busca \"mundo\"".into(),
                        text: Some("hola mundo".into()),
                    },
                    Question::Score {
                        id: "score".into(),
                        prompt: "confianza".into(),
                        min: 0.0,
                        max: 10.0,
                    },
                ],
                context: None,
                max_latency_ms: None,
            })
            .await
            .unwrap();
        assert_eq!(
            out.answers[0].value,
            AnswerValue::Text {
                value: "Arroz Diana".into(),
                probability: 0.9
            }
        );
        assert_eq!(
            out.answers[1].value,
            AnswerValue::Date {
                value: "2026-12-31".into(),
                probability: 0.9
            }
        );
        assert_eq!(
            out.answers[2].value,
            AnswerValue::Span {
                start: 5,
                end: 10,
                probability: 0.9
            }
        );
        assert_eq!(
            out.answers[3].value,
            AnswerValue::Score {
                value: 5.0,
                probability: 0.5
            }
        );
    }

    #[tokio::test]
    async fn rejects_invalid_question() {
        let m = RulesDecisionModel::new();
        let err = m.decide(req(choice("x", &[]))).await.unwrap_err();
        assert!(matches!(err, DecisionError::InvalidQuestion(_)));
    }
}
