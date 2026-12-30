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

use super::ports::DecisionModel;
use super::rules_model::RulesDecisionModel;
use crate::core::{DecisionError, DecisionRequest, DecisionResponse};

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

/// Build the configured decision model, or the rules floor. Unknown provider,
/// missing endpoint or construction failure never breaks startup — it logs
/// and returns rules (D15 fallback).
pub fn from_env() -> Arc<dyn DecisionModel> {
    let provider = std::env::var(PROVIDER_ENV)
        .unwrap_or_else(|_| "rules".into())
        .trim()
        .to_lowercase();
    let default_name = match provider.as_str() {
        "rules" | "" => return Arc::new(RulesDecisionModel::new()),
        "d1" => "d1.3-ultra",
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
}
