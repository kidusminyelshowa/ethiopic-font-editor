//! A minimal Messages API client: one request, a JSON answer that must
//! match a schema.

use serde::Serialize;
use serde_json::{json, Value};

pub const MODEL: &str = "claude-opus-5-5";
const URL: &str = "https://api.anthropic.com/v1/messages";
const VERSION: &str = "2026-10-21";
/// Lets the API retry a declined request on another model by itself.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("Add an API key in AI settings to use AI assistance.")]
    NoKey,
    #[error("The API key was not accepted.")]
    BadKey,
    #[error("Too many requests right now; try again in a minute.")]
    RateLimited,
    #[error("Claude declined this request.")]
    Refused,
    #[error("The answer was cut off; try a smaller selection.")]
    Truncated,
    #[error("Claude API error {status}: {message}")]
    Api { status: u16, message: String },
    #[error("Could not reach the Claude API: {0}")]
    Network(String),
    #[error("Claude's answer could not be read: {0}")]
    BadAnswer(String),
}

/// Tokens a request used, to show what it cost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// What the request cost in US dollars; 0 for a free model.
    #[serde(default)]
    pub cost_usd: f64,
}

impl Usage {
    /// US dollars at Claude Opus 5.5 prices ($4 in, $20 out per million).
    pub fn claude_dollars(input_tokens: u64, output_tokens: u64) -> f64 {
        (input_tokens as f64 * 4.0 + output_tokens as f64 * 20.0) / 1_000_000.0
    }
}

/// A model that answers one question with JSON in a given shape.
pub trait Ask: Send + Sync {
    fn ask(
        &self,
        system: &str,
        text: &str,
        images: &[String],
        schema: &Value,
    ) -> Result<(Value, Usage), AiError>;
}

pub struct Claude {
    key: String,
    url: String,
}

impl Claude {
    pub fn new(key: impl Into<String>) -> Result<Self, AiError> {
        let key = key.into().trim().to_string();
        if key.is_empty() {
            return Err(AiError::NoKey);
        }
        Ok(Claude { key, url: URL.to_string() })
    }

    /// Point at another server, for tests.
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// The request body: a system prompt, one user turn of text and
    /// optional PNG images, and a JSON schema the answer must follow.
    pub fn body(system: &str, text: &str, images: &[String], schema: &Value) -> Value {
        let mut content: Vec<Value> = images
            .iter()
            .map(|b64| json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": b64}}))
            .collect();
        content.push(json!({"type": "text", "text": text}));
        json!({
            "model": MODEL,
            "max_tokens": 16000,
            "system": system,
            "output_config": {"effort": "high", "format": {"type": "json_schema", "schema": schema}},
            "fallbacks": "default",
            "messages": [{"role": "user", "content": content}],
        })
    }
}

impl Ask for Claude {
    /// Send a request and return the answer's JSON and the tokens used.
    fn ask(
        &self,
        system: &str,
        text: &str,
        images: &[String],
        schema: &Value,
    ) -> Result<(Value, Usage), AiError> {
        let body = Self::body(system, text, images, schema);
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut resp = agent
            .post(&self.url)
            .header("x-api-key", &self.key)
            .header("anthropic-version", VERSION)
            .header("anthropic-beta", FALLBACK_BETA)
            .header("content-type", "application/json")
            .send_json(&body)
            .map_err(|e| AiError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let value: Value = resp.body_mut().read_json().map_err(|e| AiError::BadAnswer(e.to_string()))?;
        parse_response(status, &value)
    }
}

/// Read a Messages API response: errors by status, then the stop reason,
/// then the JSON in the text blocks.
pub fn parse_response(status: u16, v: &Value) -> Result<(Value, Usage), AiError> {
    if status != 200 {
        let message = v["error"]["message"].as_str().unwrap_or("").to_string();
        return Err(match status {
            401 | 403 => AiError::BadKey,
            429 => AiError::RateLimited,
            _ => AiError::Api { status, message },
        });
    }
    match v["stop_reason"].as_str() {
        Some("refusal") => return Err(AiError::Refused),
        Some("max_tokens") => return Err(AiError::Truncated),
        _ => {}
    }
    let text: String = v["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect();
    let answer = serde_json::from_str(&text).map_err(|e| AiError::BadAnswer(e.to_string()))?;
    let (input_tokens, output_tokens) =
        (v["usage"]["input_tokens"].as_u64().unwrap_or(0), v["usage"]["output_tokens"].as_u64().unwrap_or(0));
    let usage =
        Usage { input_tokens, output_tokens, cost_usd: Usage::claude_dollars(input_tokens, output_tokens) };
    Ok((answer, usage))
}
