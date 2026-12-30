//! HTTP decision-model adapters (D15): Liquid `d1.3-ultra`, Perplexity
//! `Decider Flash v1.3`, Ollama or any custom API speaking the Orbe JSON
//! contract (`DecisionRequest` in → `DecisionResponse` out).
//!
//! Configuration via env (documented in `docs/ARCHITECTURE.md`):
//! - `ORBE_DECISION_PROVIDER` — `rules` (default) | `d1` | `decider` | `ollama` | `custom`
//! - `ORBE_DECISION_ENDPOINT` — full HTTP(S) URL of the model endpoint
//! - `ORBE_DECISION_API_KEY` — bearer token (optional, local models ignore it)
//! - `ORBE_DECISION_MODEL` — name label returned by the adapter
//!
//! A missing endpoint or provider always falls back to the rules floor, so the
//! app stays functional offline.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use serde_json::{json, Map, Value};

use super::ports::DecisionModel;
use super::rules_model::RulesDecisionModel;
use crate::core::{
    Answer, AnswerValue, DecisionError, DecisionRequest, DecisionResponse, Question,
};

pub const PROVIDER_ENV: &str = "ORBE_DECISION_PROVIDER";
pub const ENDPOINT_ENV: &str = "ORBE_DECISION_ENDPOINT";
pub const API_KEY_ENV: &str = "ORBE_DECISION_API_KEY";
pub const MODEL_ENV: &str = "ORBE_DECISION_MODEL";

pub struct HttpDecisionModel {
    name: String,
    endpoint: String,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl HttpDecisionModel {
    pub fn new(name: &str, endpoint: &str, api_key: Option<String>) -> Result<Self, DecisionError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| DecisionError::Model(format!("http client: {e}")))?;
        Ok(Self {
            name: name.to_string(),
            endpoint: endpoint.to_string(),
            api_key,
            client,
        })
    }
}

#[async_trait]
impl DecisionModel for HttpDecisionModel {
    fn name(&self) -> &str {
        &self.name
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, DecisionError> {
        let mut call = self.client.post(&self.endpoint).json(&req);
        if let Some(key) = &self.api_key {
            call = call.bearer_auth(key);
        }
        let resp = call
            .send()
            .await
            .map_err(|e| DecisionError::Model(format!("{}: {e}", self.name)))?;
        if !resp.status().is_success() {
            return Err(DecisionError::Model(format!(
                "{}: HTTP {}",
                self.name,
                resp.status()
            )));
        }
        let body: DecisionResponse = resp
            .json()
            .await
            .map_err(|e| DecisionError::Model(format!("{}: bad response: {e}", self.name)))?;
        Ok(body)
    }
}

// ── Liquid AI hosted d1 (native /decisions/v1/systemone contract) ──────────

pub const LIQUID_DEFAULT_ENDPOINT: &str = "https://api.liquid.ai/decisions/v1/systemone";
pub const LIQUID_API_KEY_ENV: &str = "LIQUID_API_KEY";
const LIQUID_SCORE_LEVELS: usize = 5;

/// Hosted Liquid d1.3-ultra / d1.3 adapter. Translates the Orbe typed
/// questions into Liquid's `questions` object and the app context (already
/// redacted/trimmed by D14) into the `state` JSON, then maps Liquid's
/// answers/probabilities back to `DecisionResponse`.
pub struct LiquidDecisionModel {
    name: String,
    api_key: String,
    endpoint: String,
    client: reqwest::Client,
}

impl LiquidDecisionModel {
    pub fn new(
        model: &str,
        api_key: &str,
        endpoint: Option<String>,
    ) -> Result<Self, DecisionError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| DecisionError::Model(format!("http client: {e}")))?;
        Ok(Self {
            name: model.to_string(),
            api_key: api_key.to_string(),
            endpoint: endpoint.unwrap_or_else(|| LIQUID_DEFAULT_ENDPOINT.to_string()),
            client,
        })
    }
}

/// Build the Liquid request body for a `DecisionRequest`.
fn liquid_body(model: &str, req: &DecisionRequest) -> Result<Value, DecisionError> {
    let mut questions = Map::new();
    for q in &req.questions {
        let entry = match q {
            Question::Null { prompt, .. } => json!({
                "type": "noul",
                "instructions": prompt,
            }),
            Question::Choice {
                prompt, options, ..
            } => {
                let criteria: Map<String, Value> = options
                    .iter()
                    .map(|o| (o.clone(), Value::String(o.clone())))
                    .collect();
                json!({
                    "type": "choice",
                    "instructions": prompt,
                    "criteria": criteria,
                })
            }
            Question::Score {
                prompt, min, max, ..
            } => {
                let mut criteria = Vec::with_capacity(LIQUID_SCORE_LEVELS);
                for i in 0..LIQUID_SCORE_LEVELS {
                    let frac = i as f64 / (LIQUID_SCORE_LEVELS - 1) as f64;
                    criteria.push(format!("{}", min + (max - min) * frac));
                }
                json!({
                    "type": "score",
                    "instructions": prompt,
                    "criteria": criteria,
                })
            }
            Question::Text { prompt, .. } => json!({
                "type": "text",
                "instructions": prompt,
            }),
            Question::Date { prompt, .. } => json!({
                "type": "date",
                "instructions": prompt,
            }),
            // Liquid typed spans have a different shape; ask for text and
            // locate the returned span inside the provided text locally.
            Question::Span { prompt, .. } => json!({
                "type": "text",
                "instructions": prompt,
            }),
            Question::Box { prompt, .. } => json!({
                "type": "box",
                "instructions": prompt,
            }),
        };
        questions.insert(q.id().to_string(), entry);
    }
    let state = match &req.context {
        Some(ctx) => serde_json::to_value(ctx)
            .map_err(|e| DecisionError::Model(format!("context json: {e}")))?,
        None => Value::String(String::new()),
    };
    Ok(json!({
        "model": model,
        "state": state,
        "questions": Value::Object(questions),
    }))
}

fn found_probability(av: &Value, fallback: f64) -> f64 {
    match av.get("found") {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(fallback),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => av
            .get("confidence")
            .and_then(Value::as_f64)
            .unwrap_or(fallback),
    }
    .clamp(0.0, 1.0)
}

fn liquid_answer(q: &Question, av: &Value) -> Result<AnswerValue, DecisionError> {
    let invalid = |what: &str| {
        DecisionError::InvalidAnswer(format!("{}: liquid answer missing {what}", q.id()))
    };
    match q {
        Question::Null { .. } => {
            let p = av
                .get("noul")
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid("noul"))?
                .clamp(0.0, 1.0);
            let present = p >= 0.5;
            Ok(AnswerValue::Null {
                present,
                probability: if present { p } else { 1.0 - p },
            })
        }
        Question::Choice { .. } => {
            let choice = av
                .get("choice")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid("choice"))?
                .to_string();
            let prob = av
                .get("confidence")
                .and_then(Value::as_f64)
                .or_else(|| {
                    av.get("probabilities")
                        .and_then(|p| p.get(&choice))
                        .and_then(Value::as_f64)
                })
                .ok_or_else(|| invalid("confidence"))?;
            Ok(AnswerValue::Choice {
                choice,
                probability: prob.clamp(0.0, 1.0),
            })
        }
        Question::Score { min, max, .. } => {
            let score = av
                .get("score")
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid("score"))?;
            let confidence = av
                .get("confidence")
                .and_then(Value::as_f64)
                .ok_or_else(|| invalid("confidence"))?;
            let frac = (score / (LIQUID_SCORE_LEVELS - 1) as f64).clamp(0.0, 1.0);
            Ok(AnswerValue::Score {
                value: (min + (max - min) * frac).clamp(*min, *max),
                probability: confidence.clamp(0.0, 1.0),
            })
        }
        Question::Text { .. } => Ok(AnswerValue::Text {
            value: av
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            probability: found_probability(av, 0.1),
        }),
        Question::Date { .. } => Ok(AnswerValue::Date {
            value: av
                .get("date")
                .and_then(Value::as_str)
                .or_else(|| av.get("text").and_then(Value::as_str))
                .unwrap_or("")
                .to_string(),
            probability: found_probability(av, 0.1),
        }),
        Question::Span { text, .. } => {
            let found = av.get("text").and_then(Value::as_str).unwrap_or("");
            let (start, end) = match (text.as_deref(), found.is_empty()) {
                (Some(hay), false) => match hay.find(found) {
                    Some(s) => (s, s + found.len()),
                    None => (0, 0),
                },
                _ => (0, 0),
            };
            Ok(AnswerValue::Span {
                start,
                end,
                probability: found_probability(av, 0.1),
            })
        }
        Question::Box { .. } => {
            let b = av.get("box").ok_or_else(|| invalid("box"))?;
            let top = b.get("top").and_then(Value::as_f64).unwrap_or(0.0);
            let bottom = b.get("bottom").and_then(Value::as_f64).unwrap_or(1.0);
            let left = b.get("left").and_then(Value::as_f64).unwrap_or(0.0);
            let right = b.get("right").and_then(Value::as_f64).unwrap_or(1.0);
            Ok(AnswerValue::Box {
                x: left.clamp(0.0, 1.0),
                y: top.clamp(0.0, 1.0),
                w: (right - left).clamp(0.0, 1.0),
                h: (bottom - top).clamp(0.0, 1.0),
                probability: found_probability(av, 0.5),
            })
        }
    }
}

/// Map a Liquid response body back to `DecisionResponse`.
fn parse_liquid_body(
    model: &str,
    body: &Value,
    questions: &[Question],
) -> Result<DecisionResponse, DecisionError> {
    let answers = body
        .get("answers")
        .and_then(Value::as_object)
        .ok_or_else(|| DecisionError::Model("liquid response missing answers".into()))?;
    let mut out = Vec::with_capacity(questions.len());
    for q in questions {
        let av = answers
            .get(q.id())
            .ok_or_else(|| DecisionError::InvalidAnswer(format!("{}: no liquid answer", q.id())))?;
        let value = liquid_answer(q, av)?;
        value.validate(q)?;
        out.push(Answer {
            question_id: q.id().to_string(),
            value,
        });
    }
    let usage_tokens = body
        .get("usage")
        .and_then(|u| u.get("input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let _ = usage_tokens;
    Ok(DecisionResponse {
        model: body
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(model)
            .to_string(),
        answers: out,
        latency_ms: 0,
    })
}

#[async_trait]
impl DecisionModel for LiquidDecisionModel {
    fn name(&self) -> &str {
        &self.name
    }

    async fn decide(&self, req: DecisionRequest) -> Result<DecisionResponse, DecisionError> {
        for q in &req.questions {
            q.validate()?;
        }
        let body = liquid_body(&self.name, &req)?;
        let started = std::time::Instant::now();
        let resp = self
            .client
            .post(&self.endpoint)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| DecisionError::Model(format!("{}: {e}", self.name)))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(DecisionError::Model(format!(
                "{}: HTTP {status}: {}",
                self.name,
                text.chars().take(200).collect::<String>()
            )));
        }
        let parsed: Value = serde_json::from_str(&text)
            .map_err(|e| DecisionError::Model(format!("{}: bad json: {e}", self.name)))?;
        let mut out = parse_liquid_body(&self.name, &parsed, &req.questions)?;
        out.latency_ms = started.elapsed().as_millis() as u64;
        Ok(out)
    }
}

/// Resolve the Liquid API key (ORBE_DECISION_API_KEY or LIQUID_API_KEY).
pub fn liquid_api_key_from_env() -> Option<String> {
    std::env::var(API_KEY_ENV)
        .ok()
        .filter(|k| !k.is_empty())
        .or_else(|| {
            std::env::var(LIQUID_API_KEY_ENV)
                .ok()
                .filter(|k| !k.is_empty())
        })
}

/// Build the configured decision model, or the rules floor. Unknown provider,
/// missing endpoint or construction failure never breaks startup — it logs
/// and returns rules (D15 fallback).
pub fn from_env() -> Arc<dyn DecisionModel> {
    let provider = std::env::var(PROVIDER_ENV)
        .unwrap_or_else(|_| "rules".into())
        .trim()
        .to_lowercase();
    if provider == "rules" || provider.is_empty() {
        return Arc::new(RulesDecisionModel::new());
    }
    if provider == "d1" || provider == "liquid" {
        let name = std::env::var(MODEL_ENV).unwrap_or_else(|_| "d1.3-ultra".into());
        let Some(key) = liquid_api_key_from_env() else {
            tracing::warn!(
                provider = %provider,
                "no {API_KEY_ENV}/{LIQUID_API_KEY_ENV}; using rules floor"
            );
            return Arc::new(RulesDecisionModel::new());
        };
        let endpoint = std::env::var(ENDPOINT_ENV).ok().filter(|e| !e.is_empty());
        return match LiquidDecisionModel::new(&name, &key, endpoint) {
            Ok(m) => {
                tracing::info!(provider = %provider, model = %name, "Liquid decision model configured");
                Arc::new(m)
            }
            Err(e) => {
                tracing::warn!(error = %e, "Liquid decision model unavailable; using rules floor");
                Arc::new(RulesDecisionModel::new())
            }
        };
    }
    let default_name = match provider.as_str() {
        "decider" => "decider-flash-1.3",
        "ollama" => "ollama",
        _ => "custom",
    };
    let name = std::env::var(MODEL_ENV).unwrap_or_else(|_| default_name.into());
    let Ok(endpoint) = std::env::var(ENDPOINT_ENV) else {
        tracing::warn!(
            provider = %provider,
            "decision provider has no {ENDPOINT_ENV}; using rules floor"
        );
        return Arc::new(RulesDecisionModel::new());
    };
    let api_key = std::env::var(API_KEY_ENV).ok().filter(|k| !k.is_empty());
    match HttpDecisionModel::new(&name, &endpoint, api_key) {
        Ok(m) => {
            tracing::info!(provider = %provider, model = %name, "decision model configured");
            Arc::new(m)
        }
        Err(e) => {
            tracing::warn!(error = %e, "decision model unavailable; using rules floor");
            Arc::new(RulesDecisionModel::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{AnswerValue, Question};

    #[test]
    fn http_model_reports_its_name() {
        let m = HttpDecisionModel::new("d1.3-ultra", "http://127.0.0.1:1/decide", None).unwrap();
        assert_eq!(m.name(), "d1.3-ultra");
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_model_error() {
        let m = HttpDecisionModel::new("custom", "http://127.0.0.1:1/decide", None).unwrap();
        let req = DecisionRequest {
            questions: vec![Question::Null {
                id: "q".into(),
                prompt: "p".into(),
            }],
            context: None,
            max_latency_ms: None,
        };
        let err = m.decide(req).await.unwrap_err();
        assert!(matches!(err, DecisionError::Model(_)));
    }

    #[test]
    fn json_contract_roundtrips_request_and_response() {
        let req = DecisionRequest {
            questions: vec![Question::Text {
                id: "q".into(),
                prompt: "p".into(),
            }],
            context: None,
            max_latency_ms: Some(500),
        };
        let s = serde_json::to_string(&req).unwrap();
        let back: DecisionRequest = serde_json::from_str(&s).unwrap();
        assert_eq!(back.questions, req.questions);
        assert_eq!(back.max_latency_ms, Some(500));

        let resp = DecisionResponse {
            model: "custom".into(),
            answers: vec![crate::core::Answer {
                question_id: "q".into(),
                value: AnswerValue::Text {
                    value: "ok".into(),
                    probability: 0.9,
                },
            }],
            latency_ms: 12,
        };
        let s = serde_json::to_string(&resp).unwrap();
        let back: DecisionResponse = serde_json::from_str(&s).unwrap();
        assert_eq!(back, resp);
    }

    #[test]
    fn liquid_maps_questions_and_parses_real_response_shapes() {
        let questions = vec![
            Question::Choice {
                id: "intent".into(),
                prompt: "¿Qué hacer?".into(),
                options: vec!["propose_restock".into(), "ignore".into()],
            },
            Question::Null {
                id: "needs_attention".into(),
                prompt: "¿Requiere atención?".into(),
            },
            Question::Score {
                id: "urgency".into(),
                prompt: "¿Urgencia?".into(),
                min: 0.0,
                max: 10.0,
            },
            Question::Text {
                id: "note".into(),
                prompt: "¿Nota?".into(),
            },
        ];
        let req = DecisionRequest {
            questions: questions.clone(),
            context: Some(crate::core::AppContext {
                id: "ctx-1".into(),
                captured_at: chrono::Utc::now(),
                route: "/inventory".into(),
                visible_entities: vec![],
                selection: None,
                form: None,
                recent_events: vec![],
                recent_tasks: vec![],
                dom: None,
                visual: None,
                redacted_fields: vec![],
                consent: crate::core::Consent::default(),
                budget_bytes: 4096,
                bytes_used: 10,
                truncated: vec![],
                privacy_line: "privacidad".into(),
            }),
            max_latency_ms: None,
        };
        let body = liquid_body("d1.3-ultra", &req).unwrap();
        assert_eq!(body["model"], "d1.3-ultra");
        assert_eq!(body["state"]["route"], "/inventory");
        assert_eq!(body["questions"]["intent"]["type"], "choice");
        assert_eq!(body["questions"]["needs_attention"]["type"], "noul");
        assert_eq!(body["questions"]["urgency"]["type"], "score");
        assert_eq!(
            body["questions"]["urgency"]["criteria"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
        assert_eq!(body["questions"]["note"]["type"], "text");

        let response = json!({
            "model": "d1.3-ultra",
            "answers": {
                "intent": {
                    "type": "choice",
                    "choice": "propose_restock",
                    "probabilities": { "propose_restock": 0.99, "ignore": 0.01 },
                    "confidence": 0.98
                },
                "needs_attention": { "type": "noul", "noul": 0.93 },
                "urgency": {
                    "type": "score", "score": 3.0, "confidence": 0.9,
                    "probabilities": { "0": 0.0, "1": 0.0, "2": 0.1, "3": 0.9, "4": 0.0 }
                },
                "note": { "type": "text", "text": "Reponer", "found": 0.88 }
            },
            "usage": { "input_tokens": 100, "output_tokens": 0 }
        });
        let parsed = parse_liquid_body("d1.3-ultra", &response, &questions).unwrap();
        assert_eq!(parsed.model, "d1.3-ultra");
        assert_eq!(
            parsed.answers[0].value,
            AnswerValue::Choice {
                choice: "propose_restock".into(),
                probability: 0.98
            }
        );
        assert_eq!(
            parsed.answers[1].value,
            AnswerValue::Null {
                present: true,
                probability: 0.93
            }
        );
        match &parsed.answers[2].value {
            AnswerValue::Score { value, probability } => {
                assert!(
                    (*value - 7.5).abs() < 1e-9,
                    "score index 3 of 0..4 → 7.5, got {value}"
                );
                assert!((*probability - 0.9).abs() < 1e-9);
            }
            other => panic!("expected score, got {other:?}"),
        }
        assert_eq!(
            parsed.answers[3].value,
            AnswerValue::Text {
                value: "Reponer".into(),
                probability: 0.88
            }
        );
    }
}
