use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub provider: LlmProviderType,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub context_window: usize,
}

impl Channel {
    pub fn new_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub active_channel_id: Option<String>,
    #[serde(default)]
    pub scan_depth: ScanDepth,
    #[serde(default)]
    pub telegram_token: String,
    #[serde(default)]
    pub telegram_chat_id: String,
    #[serde(default)]
    pub schedule: ScheduleConfig,

    // Legacy fields — kept for migration only. On load we fold them into a
    // default channel if `channels` is empty. Not written back out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<LlmProviderType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LlmProviderType {
    Anthropic,
    OpenaiCompatible,
    ClaudeCodeSdk,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ScanDepth {
    Fast,
    Standard,
    Deep,
}

impl Default for ScanDepth {
    fn default() -> Self {
        Self::Standard
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleConfig {
    pub enabled: bool,
    pub every_days: u32,
    pub time: String,
    pub depth: ScanDepth,
    pub prompt: String,
    pub tz: String,
    pub next_run: Option<String>,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            every_days: 7,
            time: "09:00".into(),
            depth: ScanDepth::Standard,
            prompt: String::new(),
            tz: "Asia/Taipei".into(),
            next_run: None,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            channels: vec![],
            active_channel_id: None,
            scan_depth: ScanDepth::Standard,
            telegram_token: String::new(),
            telegram_chat_id: String::new(),
            schedule: ScheduleConfig::default(),
            provider: None,
            api_key: None,
            base_url: None,
            model: None,
            context_window: None,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let dir = std::env::current_dir().unwrap_or_default().join("data");
        std::fs::create_dir_all(&dir).ok();
        dir.join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let mut cfg: Self = if path.exists() {
            let data = std::fs::read_to_string(&path).unwrap_or_default();
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            Self::default()
        };
        cfg.migrate_legacy();
        cfg
    }

    /// If loaded config has only legacy single-channel fields, migrate them into
    /// `channels` as a single default channel and pick it as active.
    fn migrate_legacy(&mut self) {
        if !self.channels.is_empty() {
            // clear legacy fields so they don't leak back into save()
            self.provider = None;
            self.api_key = None;
            self.base_url = None;
            self.model = None;
            self.context_window = None;
            return;
        }
        let api_key = self.api_key.take().unwrap_or_default();
        let base_url = self.base_url.take().unwrap_or_default();
        let model = self.model.take().unwrap_or_else(|| "gpt-4o".into());
        let ctx = self.context_window.take().unwrap_or(200_000);
        let provider = self
            .provider
            .take()
            .unwrap_or(LlmProviderType::OpenaiCompatible);

        // Only create a migrated channel if there is something meaningful saved.
        if !api_key.is_empty() || !base_url.is_empty() {
            let name = match &provider {
                LlmProviderType::Anthropic => format!("Anthropic · {}", model),
                LlmProviderType::OpenaiCompatible => format!("OpenAI 相容 · {}", model),
                LlmProviderType::ClaudeCodeSdk => format!("Claude Code SDK · {}", model),
            };
            let ch = Channel {
                id: Channel::new_id(),
                name,
                provider,
                api_key,
                base_url,
                model,
                context_window: ctx,
            };
            self.active_channel_id = Some(ch.id.clone());
            self.channels.push(ch);
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::config_path();
        let data = serde_json::to_string_pretty(self)?;
        std::fs::write(path, data)?;
        Ok(())
    }

    /// Return the currently active channel, if any.
    pub fn active_channel(&self) -> Option<&Channel> {
        let id = self.active_channel_id.as_ref()?;
        self.channels.iter().find(|c| &c.id == id)
    }
}

pub type SharedConfig = Arc<RwLock<AppConfig>>;
