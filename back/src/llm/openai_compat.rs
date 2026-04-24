use super::*;
use reqwest::Client;
use serde_json::json;

pub struct OpenAiCompatClient {
    client: Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl OpenAiCompatClient {
    pub fn new(base_url: &str, api_key: &str, model: &str) -> Self {
        Self {
            client: Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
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
        let mut msgs = vec![json!({
            "role": "system",
            "content": system,
        })];

        for m in messages {
            msgs.push(serde_json::to_value(m)?);
        }

        let mut body = json!({
            "model": self.model,
            "messages": msgs,
            "max_tokens": 8192,
        });

        if !tools.is_empty() {
            body["tools"] = serde_json::to_value(tools)?;
        }

        let url = format!("{}/v1/chat/completions", self.base_url);

        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;

        if !status.is_success() {
            anyhow::bail!("LLM API error ({}): {}", status, text);
        }

        let parsed: serde_json::Value = serde_json::from_str(&text)?;

        let choice = parsed["choices"]
            .as_array()
            .and_then(|c| c.first())
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        let message = &choice["message"];
        let finish_reason = choice["finish_reason"]
            .as_str()
            .unwrap_or("stop")
            .to_string();

        let content = message["content"].as_str().map(|s| s.to_string());

        let tool_calls = if let Some(tcs) = message["tool_calls"].as_array() {
            tcs.iter()
                .filter_map(|tc| serde_json::from_value(tc.clone()).ok())
                .collect()
        } else {
            vec![]
        };

        Ok(ChatResponse {
            content,
            tool_calls,
            finish_reason,
        })
    }
}
