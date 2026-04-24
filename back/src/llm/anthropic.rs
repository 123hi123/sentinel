use super::*;
use reqwest::Client;
use serde_json::{json, Value};

pub struct AnthropicClient {
    client: Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl AnthropicClient {
    pub fn new(base_url: &str, api_key: &str, model: &str) -> Self {
        // Anthropic's canonical endpoint is /v1/messages. Accept either a bare
        // host (https://api.anthropic.com), a host-with-v1 (…/v1), or the full
        // path — strip the trailing /v1 so we can re-append cleanly.
        let trimmed = base_url.trim_end_matches('/').to_string();
        let normalized = trimmed
            .strip_suffix("/v1/messages")
            .or_else(|| trimmed.strip_suffix("/v1"))
            .map(|s| s.to_string())
            .unwrap_or(trimmed);
        Self {
            client: Client::new(),
            base_url: normalized,
            api_key: api_key.to_string(),
            model: model.to_string(),
        }
    }

    pub async fn chat(
        &self,
        system: &str,
        messages: &[ChatMessage],
        tools: &[ToolDefinition],
    ) -> anyhow::Result<ChatResponse> {
        let anthropic_messages = Self::to_anthropic_messages(messages)?;
        let anthropic_tools = Self::to_anthropic_tools(tools);

        let mut body = json!({
            "model": self.model,
            "max_tokens": 8192,
            "system": system,
            "messages": anthropic_messages,
            // Explicitly disable extended thinking: reasoning models otherwise
            // require preserving <thinking> content blocks across turns and
            // reject our tool-use ReAct loop with
            //   "This model does not support assistant message prefill.
            //    The conversation must end with a user message."
            // The agent doesn't need chain-of-thought output, so disable.
            "thinking": { "type": "disabled" },
        });

        if !anthropic_tools.is_empty() {
            body["tools"] = Value::Array(anthropic_tools);
        }

        let url = format!("{}/v1/messages", self.base_url);

        let resp = self
            .client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;

        if !status.is_success() {
            anyhow::bail!("Anthropic API error ({}): {}", status, text);
        }

        let parsed: Value = serde_json::from_str(&text)?;
        Self::from_anthropic_response(&parsed)
    }

    /// Convert OpenAI-style ChatMessage sequence to Anthropic's content-blocks format.
    ///
    /// Anthropic requires alternating user/assistant turns; tool results must
    /// be delivered as user messages whose content is a list containing
    /// `{type: "tool_result", tool_use_id, content}` blocks.
    fn to_anthropic_messages(messages: &[ChatMessage]) -> anyhow::Result<Vec<Value>> {
        let mut out: Vec<Value> = Vec::with_capacity(messages.len());

        // We need to group consecutive tool results into a single user message.
        let mut pending_tool_results: Vec<Value> = Vec::new();

        let flush_pending = |pending: &mut Vec<Value>, out: &mut Vec<Value>| {
            if !pending.is_empty() {
                out.push(json!({
                    "role": "user",
                    "content": std::mem::take(pending),
                }));
            }
        };

        for m in messages {
            match m.role.as_str() {
                "tool" => {
                    let tool_use_id = m
                        .tool_call_id
                        .clone()
                        .unwrap_or_else(|| "unknown".to_string());
                    let content_str = match &m.content {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    pending_tool_results.push(json!({
                        "type": "tool_result",
                        "tool_use_id": tool_use_id,
                        "content": content_str,
                    }));
                }
                "user" => {
                    flush_pending(&mut pending_tool_results, &mut out);
                    let content = Self::user_or_assistant_content(&m.content);
                    out.push(json!({ "role": "user", "content": content }));
                }
                "assistant" => {
                    flush_pending(&mut pending_tool_results, &mut out);
                    let mut blocks: Vec<Value> = Vec::new();
                    if let Some(text) = Self::string_from_content(&m.content) {
                        if !text.is_empty() {
                            blocks.push(json!({ "type": "text", "text": text }));
                        }
                    }
                    if let Some(tcs) = &m.tool_calls {
                        for tc in tcs {
                            let input: Value = serde_json::from_str(&tc.function.arguments)
                                .unwrap_or(Value::Object(serde_json::Map::new()));
                            blocks.push(json!({
                                "type": "tool_use",
                                "id": tc.id,
                                "name": tc.function.name,
                                "input": input,
                            }));
                        }
                    }
                    if blocks.is_empty() {
                        blocks.push(json!({ "type": "text", "text": "" }));
                    }
                    out.push(json!({ "role": "assistant", "content": blocks }));
                }
                _ => {
                    // Skip any unknown roles (system should come via top-level).
                }
            }
        }
        flush_pending(&mut pending_tool_results, &mut out);
        Ok(out)
    }

    fn string_from_content(v: &Value) -> Option<String> {
        match v {
            Value::String(s) => Some(s.clone()),
            Value::Null => None,
            other => Some(other.to_string()),
        }
    }

    fn user_or_assistant_content(v: &Value) -> Value {
        match v {
            Value::String(_) => v.clone(),
            Value::Null => Value::String(String::new()),
            _ => Value::String(v.to_string()),
        }
    }

    /// Convert OpenAI-style function tools to Anthropic's tool schema.
    fn to_anthropic_tools(tools: &[ToolDefinition]) -> Vec<Value> {
        tools
            .iter()
            .map(|t| {
                json!({
                    "name": t.function.name,
                    "description": t.function.description,
                    "input_schema": t.function.parameters,
                })
            })
            .collect()
    }

    /// Convert an Anthropic /v1/messages response back into the common
    /// ChatResponse shape the orchestrator already understands.
    fn from_anthropic_response(parsed: &Value) -> anyhow::Result<ChatResponse> {
        let content_arr = parsed["content"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Anthropic response missing content array"))?;

        let mut text_parts: Vec<String> = Vec::new();
        let mut tool_calls: Vec<ToolCall> = Vec::new();

        for block in content_arr {
            match block["type"].as_str().unwrap_or("") {
                "text" => {
                    if let Some(s) = block["text"].as_str() {
                        text_parts.push(s.to_string());
                    }
                }
                "tool_use" => {
                    let id = block["id"].as_str().unwrap_or("").to_string();
                    let name = block["name"].as_str().unwrap_or("").to_string();
                    let input = block.get("input").cloned().unwrap_or(Value::Null);
                    let arguments = serde_json::to_string(&input).unwrap_or("{}".to_string());
                    tool_calls.push(ToolCall {
                        id,
                        call_type: "function".to_string(),
                        function: FunctionCall { name, arguments },
                    });
                }
                _ => {
                    // Ignore other block types (thinking, etc.) for now.
                }
            }
        }

        let finish_reason = match parsed["stop_reason"].as_str().unwrap_or("end_turn") {
            "tool_use" => "tool_calls",
            "max_tokens" => "length",
            _ => "stop",
        }
        .to_string();

        let content = if text_parts.is_empty() {
            None
        } else {
            Some(text_parts.join(""))
        };

        Ok(ChatResponse {
            content,
            tool_calls,
            finish_reason,
        })
    }
}
