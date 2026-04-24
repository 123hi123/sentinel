pub mod anthropic;
pub mod openai_compat;

use crate::config::LlmProviderType;
use serde::{Deserialize, Serialize};

/// Unified LLM client that dispatches to the right provider backend while
/// exposing the same `chat()` interface the orchestrator already uses.
pub enum LlmClient {
    OpenAi(openai_compat::OpenAiCompatClient),
    Anthropic(anthropic::AnthropicClient),
}

impl LlmClient {
    pub fn build(provider: &LlmProviderType, base_url: &str, api_key: &str, model: &str) -> Self {
        match provider {
            LlmProviderType::Anthropic => {
                LlmClient::Anthropic(anthropic::AnthropicClient::new(base_url, api_key, model))
            }
            // Claude Code SDK not wired yet — fall back to OpenAI-compatible so
            // users who misclick don't hit a panic. TODO: dedicated client.
            _ => LlmClient::OpenAi(openai_compat::OpenAiCompatClient::new(
                base_url, api_key, model,
            )),
        }
    }

    pub async fn chat(
        &self,
        system: &str,
        messages: &[ChatMessage],
        tools: &[ToolDefinition],
    ) -> anyhow::Result<ChatResponse> {
        match self {
            LlmClient::OpenAi(c) => c.chat(system, messages, tools).await,
            LlmClient::Anthropic(c) => c.chat(system, messages, tools).await,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: FunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub function: FunctionDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct ChatResponse {
    pub content: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: String,
}
