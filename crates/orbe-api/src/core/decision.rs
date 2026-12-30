//! Typed decisions (D15 / SPEC C24): swappable decision model protocol.
//!
//! A model answers typed questions (null · choice · score · text · date ·
//! span · box) with **calibrated probabilities**. The harness routes every
//! answer through thresholds (auto / confirm / reject); rules are the floor,
//! a model is the upgrade.

use serde::{Deserialize, Serialize};

/// Answers at/above this probability are applied without asking.
pub const DEFAULT_AUTO_THRESHOLD: f64 = 0.85;
/// Answers at/above this (and below auto) are proposed for confirmation.
pub const DEFAULT_CONFIRM_THRESHOLD: f64 = 0.60;

#[derive(Debug, thiserror::Error)]
pub enum DecisionError {
    #[error("invalid question: {0}")]
    InvalidQuestion(String),
    #[error("invalid answer: {0}")]
    InvalidAnswer(String),
    #[error("decision model failed: {0}")]
    Model(String),
}

/// Typed question kinds (the `d1`/`Decider` vocabulary).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Question {
    /// Boolean presence (noul/null): does the stated thing exist?
    Null {
        id: String,
        prompt: String,
    },
    Choice {
        id: String,
        prompt: String,
        options: Vec<String>,
    },
    Score {
        id: String,
        prompt: String,
        min: f64,
        max: f64,
    },
    Text {
        id: String,
        prompt: String,
    },
    Date {
        id: String,
        prompt: String,
    },
    /// Character span inside `text` (or the prompt's quoted target).
    Span {
        id: String,
        prompt: String,
        #[serde(default)]
        text: Option<String>,
    },
    /// Bounding box in normalized 0..1 coordinates.
    Box {
        id: String,
        prompt: String,
    },
}

impl Question {
    pub fn id(&self) -> &str {
        match self {
            Question::Null { id, .. }
            | Question::Choice { id, .. }
            | Question::Score { id, .. }
            | Question::Text { id, .. }
            | Question::Date { id, .. }
            | Question::Span { id, .. }
            | Question::Box { id, .. } => id,
        }
    }

    pub fn prompt(&self) -> &str {
        match self {
            Question::Null { prompt, .. }
            | Question::Choice { prompt, .. }
            | Question::Score { prompt, .. }
            | Question::Text { prompt, .. }
            | Question::Date { prompt, .. }
            | Question::Span { prompt, .. }
            | Question::Box { prompt, .. } => prompt,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Question::Null { .. } => "null",
            Question::Choice { .. } => "choice",
            Question::Score { .. } => "score",
            Question::Text { .. } => "text",
            Question::Date { .. } => "date",
            Question::Span { .. } => "span",
            Question::Box { .. } => "box",
        }
    }

    pub fn validate(&self) -> Result<(), DecisionError> {
        if self.id().trim().is_empty() {
            return Err(DecisionError::InvalidQuestion(
                "id must not be empty".into(),
            ));
        }
        if self.prompt().trim().is_empty() {
            return Err(DecisionError::InvalidQuestion(
                "prompt must not be empty".into(),
            ));
        }
        match self {
            Question::Choice { options, .. } => {
                if options.is_empty() {
                    return Err(DecisionError::InvalidQuestion(format!(
                        "{}: choice needs at least one option",
                        self.id()
                    )));
                }
                if options.iter().any(|o| o.trim().is_empty()) {
                    return Err(DecisionError::InvalidQuestion(format!(
                        "{}: empty option",
                        self.id()
                    )));
                }
                for (i, a) in options.iter().enumerate() {
                    if options[i + 1..].iter().any(|b| a.eq_ignore_ascii_case(b)) {
                        return Err(DecisionError::InvalidQuestion(format!(
                            "{}: duplicate option `{a}`",
                            self.id()
                        )));
                    }
                }
            }
            Question::Score { min, max, .. }
                if !min.is_finite() || !max.is_finite() || min >= max =>
            {
                return Err(DecisionError::InvalidQuestion(format!(
                    "{}: score range must be min < max",
                    self.id()
                )));
            }
            _ => {}
        }
        Ok(())
    }
}

/// One typed answer with calibrated probability in `[0, 1]`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum AnswerValue {
    Null {
        present: bool,
        probability: f64,
    },
    Choice {
        choice: String,
        probability: f64,
    },
    Score {
        value: f64,
        probability: f64,
    },
    Text {
        value: String,
        probability: f64,
    },
    Date {
        value: String,
        probability: f64,
    },
    Span {
        start: usize,
        end: usize,
        probability: f64,
    },
    Box {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        probability: f64,
    },
}

impl AnswerValue {
    pub fn probability(&self) -> f64 {
        match self {
            AnswerValue::Null { probability, .. }
            | AnswerValue::Choice { probability, .. }
            | AnswerValue::Score { probability, .. }
            | AnswerValue::Text { probability, .. }
            | AnswerValue::Date { probability, .. }
            | AnswerValue::Span { probability, .. }
            | AnswerValue::Box { probability, .. } => *probability,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            AnswerValue::Null { .. } => "null",
            AnswerValue::Choice { .. } => "choice",
            AnswerValue::Score { .. } => "score",
            AnswerValue::Text { .. } => "text",
            AnswerValue::Date { .. } => "date",
            AnswerValue::Span { .. } => "span",
            AnswerValue::Box { .. } => "box",
        }
    }

    /// Probability in `[0, 1]`, type matches the question, value in range.
    pub fn validate(&self, q: &Question) -> Result<(), DecisionError> {
        let p = self.probability();
        if !p.is_finite() || !(0.0..=1.0).contains(&p) {
            return Err(DecisionError::InvalidAnswer(format!(
                "{}: probability {p} out of [0,1]",
                q.id()
            )));
        }
        if self.kind() != q.kind() {
            return Err(DecisionError::InvalidAnswer(format!(
                "{}: expected {} answer, got {}",
                q.id(),
                q.kind(),
                self.kind()
            )));
        }
        match (self, q) {
            (AnswerValue::Choice { choice, .. }, Question::Choice { options, .. }) => {
                if !options.iter().any(|o| o.eq_ignore_ascii_case(choice)) {
                    return Err(DecisionError::InvalidAnswer(format!(
                        "{}: choice `{choice}` is not one of the options",
                        q.id()
                    )));
                }
            }
            (AnswerValue::Score { value, .. }, Question::Score { min, max, .. }) => {
                if *value < *min || *value > *max {
                    return Err(DecisionError::InvalidAnswer(format!(
                        "{}: score {value} out of [{min},{max}]",
                        q.id()
                    )));
                }
            }
            (AnswerValue::Span { start, end, .. }, Question::Span { text, .. }) => {
                if start > end {
                    return Err(DecisionError::InvalidAnswer(format!(
                        "{}: span start > end",
                        q.id()
                    )));
                }
                if let Some(t) = text {
                    if *end > t.len() {
                        return Err(DecisionError::InvalidAnswer(format!(
                            "{}: span {end} past text length {}",
                            q.id(),
                            t.len()
                        )));
                    }
                }
            }
            (AnswerValue::Box { x, y, w, h, .. }, Question::Box { .. }) => {
                let in_unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
                if !(in_unit(*x) && in_unit(*y) && in_unit(*w) && in_unit(*h)) {
                    return Err(DecisionError::InvalidAnswer(format!(
                        "{}: box must be normalized to 0..1",
                        q.id()
                    )));
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Answer {
    pub question_id: String,
    pub value: AnswerValue,
}

/// What the model returned (wire contract shared by all adapters).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionResponse {
    pub model: String,
    pub answers: Vec<Answer>,
    #[serde(default)]
    pub latency_ms: u64,
}

/// Input to any `DecisionModel` adapter.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct DecisionRequest {
    pub questions: Vec<Question>,
    #[serde(default)]
    pub context: Option<crate::core::AppContext>,
    #[serde(default)]
    pub max_latency_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ConfidenceBand {
    /// `p >= auto`: apply without asking.
    Auto,
    /// `confirm <= p < auto`: propose, ask the user.
    Confirm,
    /// `p < confirm` or missing/invalid answer: do not act.
    Reject,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Thresholds {
    pub auto: f64,
    pub confirm: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            auto: DEFAULT_AUTO_THRESHOLD,
            confirm: DEFAULT_CONFIRM_THRESHOLD,
        }
    }
}

impl Thresholds {
    pub fn validate(&self) -> Result<(), DecisionError> {
        let in_unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
        if !in_unit(self.auto) || !in_unit(self.confirm) || self.confirm > self.auto {
            return Err(DecisionError::InvalidQuestion(format!(
                "thresholds must satisfy 0 <= confirm <= auto <= 1 (auto={}, confirm={})",
                self.auto, self.confirm
            )));
        }
        Ok(())
    }

    pub fn band(&self, probability: f64) -> ConfidenceBand {
        if probability >= self.auto {
            ConfidenceBand::Auto
        } else if probability >= self.confirm {
            ConfidenceBand::Confirm
        } else {
            ConfidenceBand::Reject
        }
    }
}

/// One routed answer: band + why it was rejected (missing/mismatch).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RoutedAnswer {
    pub question_id: String,
    pub question_kind: String,
    pub band: ConfidenceBand,
    pub probability: f64,
    pub answer: Option<AnswerValue>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Route every question's answer through the thresholds. A missing or invalid
/// answer is `Reject` (never silently applied).
pub fn route(
    response: &DecisionResponse,
    questions: &[Question],
    thresholds: &Thresholds,
) -> Vec<RoutedAnswer> {
    questions
        .iter()
        .map(|q| {
            let found = response.answers.iter().find(|a| a.question_id == q.id());
            match found {
                None => RoutedAnswer {
                    question_id: q.id().into(),
                    question_kind: q.kind().into(),
                    band: ConfidenceBand::Reject,
                    probability: 0.0,
                    answer: None,
                    reason: Some("no answer for question".into()),
                },
                Some(a) => match a.value.validate(q) {
                    Err(e) => RoutedAnswer {
                        question_id: q.id().into(),
                        question_kind: q.kind().into(),
                        band: ConfidenceBand::Reject,
                        probability: a.value.probability(),
                        answer: None,
                        reason: Some(e.to_string()),
                    },
                    Ok(()) => {
                        let p = a.value.probability();
                        RoutedAnswer {
                            question_id: q.id().into(),
                            question_kind: q.kind().into(),
                            band: thresholds.band(p),
                            probability: p,
                            answer: Some(a.value.clone()),
                            reason: None,
                        }
                    }
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice_q() -> Question {
        Question::Choice {
            id: "intent".into(),
            prompt: "¿Reponer o borrar?".into(),
            options: vec!["reponer".into(), "borrar".into()],
        }
    }

    #[test]
    fn validates_question_shapes() {
        assert!(choice_q().validate().is_ok());
        let empty = Question::Choice {
            id: "q".into(),
            prompt: "p".into(),
            options: vec![],
        };
        assert!(empty.validate().is_err());
        let dup = Question::Choice {
            id: "q".into(),
            prompt: "p".into(),
            options: vec!["A".into(), "a".into()],
        };
        assert!(dup.validate().is_err());
        let score = Question::Score {
            id: "q".into(),
            prompt: "p".into(),
            min: 5.0,
            max: 5.0,
        };
        assert!(score.validate().is_err());
        let no_id = Question::Text {
            id: " ".into(),
            prompt: "p".into(),
        };
        assert!(no_id.validate().is_err());
    }

    #[test]
    fn validates_answers_against_questions() {
        let q = choice_q();
        let ok = AnswerValue::Choice {
            choice: "Reponer".into(),
            probability: 0.9,
        };
        ok.validate(&q).unwrap();
        let bad_choice = AnswerValue::Choice {
            choice: "otro".into(),
            probability: 0.9,
        };
        assert!(bad_choice.validate(&q).is_err());
        let bad_prob = AnswerValue::Choice {
            choice: "reponer".into(),
            probability: 1.2,
        };
        assert!(bad_prob.validate(&q).is_err());
        let wrong_kind = AnswerValue::Text {
            value: "x".into(),
            probability: 0.9,
        };
        assert!(wrong_kind.validate(&q).is_err());

        let span_q = Question::Span {
            id: "s".into(),
            prompt: "localiza".into(),
            text: Some("hola mundo".into()),
        };
        AnswerValue::Span {
            start: 0,
            end: 4,
            probability: 0.9,
        }
        .validate(&span_q)
        .unwrap();
        assert!(AnswerValue::Span {
            start: 0,
            end: 99,
            probability: 0.9
        }
        .validate(&span_q)
        .is_err());

        let box_q = Question::Box {
            id: "b".into(),
            prompt: "caja".into(),
        };
        assert!(AnswerValue::Box {
            x: 0.1,
            y: 0.1,
            w: 0.5,
            h: 0.5,
            probability: 0.9
        }
        .validate(&box_q)
        .is_ok());
        assert!(AnswerValue::Box {
            x: 1.2,
            y: 0.0,
            w: 0.1,
            h: 0.1,
            probability: 0.9
        }
        .validate(&box_q)
        .is_err());
    }

    #[test]
    fn thresholds_band_and_validate() {
        let t = Thresholds::default();
        t.validate().unwrap();
        assert_eq!(t.band(0.95), ConfidenceBand::Auto);
        assert_eq!(t.band(0.85), ConfidenceBand::Auto);
        assert_eq!(t.band(0.70), ConfidenceBand::Confirm);
        assert_eq!(t.band(0.60), ConfidenceBand::Confirm);
        assert_eq!(t.band(0.59), ConfidenceBand::Reject);
        assert!(Thresholds {
            auto: 0.5,
            confirm: 0.7
        }
        .validate()
        .is_err());
        assert!(Thresholds {
            auto: 1.5,
            confirm: 0.5
        }
        .validate()
        .is_err());
    }

    #[test]
    fn routes_answers_and_rejects_missing_or_invalid() {
        let t = Thresholds::default();
        let questions = vec![
            choice_q(),
            Question::Score {
                id: "qty".into(),
                prompt: "¿Cuánto?".into(),
                min: 0.0,
                max: 100.0,
            },
            Question::Text {
                id: "note".into(),
                prompt: "nota".into(),
            },
        ];
        let response = DecisionResponse {
            model: "m".into(),
            answers: vec![
                Answer {
                    question_id: "intent".into(),
                    value: AnswerValue::Choice {
                        choice: "reponer".into(),
                        probability: 0.9,
                    },
                },
                Answer {
                    question_id: "qty".into(),
                    value: AnswerValue::Score {
                        value: 12.0,
                        probability: 0.7,
                    },
                },
            ],
            latency_ms: 3,
        };
        let routed = route(&response, &questions, &t);
        assert_eq!(routed.len(), 3);
        assert_eq!(routed[0].band, ConfidenceBand::Auto);
        assert_eq!(routed[1].band, ConfidenceBand::Confirm);
        assert_eq!(routed[2].band, ConfidenceBand::Reject);
        assert!(routed[2].answer.is_none());
        assert!(routed[2].reason.as_deref().unwrap().contains("no answer"));
    }

    #[test]
    fn all_question_kinds_roundtrip_json() {
        let qs = vec![
            Question::Null {
                id: "n".into(),
                prompt: "existe".into(),
            },
            choice_q(),
            Question::Score {
                id: "s".into(),
                prompt: "score".into(),
                min: 0.0,
                max: 1.0,
            },
            Question::Text {
                id: "t".into(),
                prompt: "text".into(),
            },
            Question::Date {
                id: "d".into(),
                prompt: "date".into(),
            },
            Question::Span {
                id: "sp".into(),
                prompt: "span".into(),
                text: None,
            },
            Question::Box {
                id: "b".into(),
                prompt: "box".into(),
            },
        ];
        let json = serde_json::to_string(&qs).unwrap();
        assert!(json.contains("\"type\":\"choice\""));
        let back: Vec<Question> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, qs);
    }
}
