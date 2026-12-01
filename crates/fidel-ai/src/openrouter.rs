//! OpenRouter: many models, including free open ones, behind one
//! OpenAI-style chat API. Models differ in what they support, so the
//! answer is checked here: a request without a JSON schema is retried
//! when the model rejects one, and an answer that is not JSON is asked
//! for again once.

use serde_json::{json, Value};

use crate::client::{AiError, Ask, Usage};

const URL: &str = "https://openrouter.ai/api/v1/chat/completions";
/// Gemma 4 31B, as OpenRouter's guide for it names it.
pub const DEFAULT_MODEL: &str = "google/gemma-4-31b-it";

pub struct OpenRouter {
    key: String,
    model: String,
    url: String,
}

impl OpenRouter {
    pub fn new(key: impl Into<String>, model: impl Into<String>) -> Result<Self, AiError> {
        let key = key.into().trim().to_string();
        if key.is_empty() {
            return Err(AiError::NoKey);
        }
        let model = model.into().trim().to_string();
        let model = if model.is_empty() { DEFAULT_MODEL.to_string() } else { model };
        Ok(OpenRouter { key, model, url: URL.to_string() })
    }

    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// The chat request. The schema also goes in the prompt, for models
    /// that ignore `response_format`.
    pub fn body(
        &self,
        system: &str,
        text: &str,
        images: &[String],
        schema: &Value,
        structured: bool,
    ) -> Value {
        let mut content = vec![json!({"type": "text", "text": text})];
        content.extend(images.iter().map(
            |b64| json!({"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{b64}")}}),
        ));
        let system = format!(
            "{system}\n\nAnswer with one JSON object only, no other text, matching this JSON schema:\n{}",
            serde_json::to_string(schema).unwrap_or_default()
        );
        let mut body = json!({
            "model": self.model,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": content}],
            "max_tokens": 8000,
        });
        if structured {
            body["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "answer", "strict": true, "schema": schema}});
        }
        body
    }

    fn post(&self, body: &Value) -> Result<(u16, Value), AiError> {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut resp = agent
            .post(&self.url)
            .header("authorization", &format!("Bearer {}", self.key))
            .header("content-type", "application/json")
            .header("x-title", "Hohe")
            .send_json(body)
            .map_err(|e| AiError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let value = resp.body_mut().read_json().map_err(|e| AiError::BadAnswer(e.to_string()))?;
        Ok((status, value))
    }
}

/// Pull a JSON object out of a model's text: bare, or inside a ``` fence,
/// or between the first { and the last }.
pub fn extract_json(text: &str) -> Option<Value> {
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return v.is_object().then_some(v);
    }
    let start = t.find('{')?;
    let end = t.rfind('}')?;
    serde_json::from_str::<Value>(&t[start..=end]).ok().filter(Value::is_object)
}

/// Read a chat completion: errors by status, then the message text.
pub fn parse_response(status: u16, v: &Value) -> Result<(String, Usage), AiError> {
    if status != 200 || v.get("error").is_some_and(|e| !e.is_null()) {
        let message = v["error"]["message"].as_str().unwrap_or("").to_string();
        let code = v["error"]["code"].as_u64().map_or(status, |c| c as u16);
        return Err(match code {
            401 => AiError::BadKey,
            402 => AiError::Api { status: code, message: "Not enough OpenRouter credits.".into() },
            403 => AiError::Api { status: code, message: format!("OpenRouter refused the key: {message}") },
            404 => {
                AiError::Api { status: code, message: format!("No provider serves this model: {message}") }
            }
            429 => AiError::RateLimited,
            502 => AiError::Api { status: code, message: "The model failed upstream; try again.".into() },
            _ => AiError::Api { status: code, message },
        });
    }
    let choice = &v["choices"][0];
    if choice["finish_reason"] == "length" {
        return Err(AiError::Truncated);
    }
    let text = choice["message"]["content"].as_str().unwrap_or_default().to_string();
    let usage = Usage {
        input_tokens: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
        output_tokens: v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
        cost_usd: v["usage"]["cost"].as_f64().unwrap_or(0.0),
    };
    Ok((text, usage))
}

fn add(a: Usage, b: Usage) -> Usage {
    Usage {
        input_tokens: a.input_tokens + b.input_tokens,
        output_tokens: a.output_tokens + b.output_tokens,
        cost_usd: a.cost_usd + b.cost_usd,
    }
}

impl Ask for OpenRouter {
    fn ask(
        &self,
        system: &str,
        text: &str,
        images: &[String],
        schema: &Value,
    ) -> Result<(Value, Usage), AiError> {
        let (mut status, mut v) = self.post(&self.body(system, text, images, schema, true))?;
        // Some models take no JSON schema; ask again without one.
        if status == 400
            && v["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("response_format") || m.contains("json"))
        {
            (status, v) = self.post(&self.body(system, text, images, schema, false))?;
        }
        let (answer, usage) = parse_response(status, &v)?;
        if let Some(json) = extract_json(&answer) {
            return Ok((json, usage));
        }
        // One more try, showing the model what went wrong.
        let mut retry = self.body(system, text, images, schema, false);
        let messages = retry["messages"].as_array_mut().expect("built above");
        messages.push(json!({"role": "assistant", "content": answer}));
        messages.push(
            json!({"role": "user", "content": "That was not valid JSON. Reply with the JSON object only."}),
        );
        let (status, v) = self.post(&retry)?;
        let (again, more) = parse_response(status, &v)?;
        let json = extract_json(&again)
            .ok_or_else(|| AiError::BadAnswer("the model did not answer in JSON".into()))?;
        Ok((json, add(usage, more)))
    }
}
