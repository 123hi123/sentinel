use async_graphql::*;

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ScanDepthGql {
    #[graphql(name = "QUICK")]
    Quick,
    #[graphql(name = "STANDARD")]
    Standard,
    #[graphql(name = "DEEP")]
    Deep,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq, Debug)]
pub enum ScanStateGql {
    #[graphql(name = "IDLE")]
    Idle,
    #[graphql(name = "SCANNING")]
    Scanning,
    #[graphql(name = "COMPLETED")]
    Completed,
    #[graphql(name = "ERROR")]
    Error,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum LlmProviderGql {
    #[graphql(name = "ANTHROPIC")]
    Anthropic,
    #[graphql(name = "OPENAI_COMPATIBLE")]
    OpenaiCompatible,
    #[graphql(name = "CLAUDE_CODE_SDK")]
    ClaudeCodeSdk,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
pub enum ExportFormatGql {
    #[graphql(name = "JSON")]
    Json,
    #[graphql(name = "HTML")]
    Html,
    #[graphql(name = "MARKDOWN")]
    Markdown,
}

#[derive(SimpleObject, Clone)]
pub struct EvidenceGql {
    pub source_command: String,
    pub observed: String,
    pub expected: String,
    pub location: Option<String>,
}

#[derive(SimpleObject, Clone)]
pub struct FindingGql {
    pub id: ID,
    pub severity: String,
    pub confidence: String,
    pub category: String,
    pub title: String,
    pub description: String,
    pub evidence: EvidenceGql,
    pub references: Vec<String>,
    pub recommendation: String,
}

#[derive(SimpleObject, Clone)]
pub struct ScanStatsGql {
    pub critical: i32,
    pub high: i32,
    pub medium: i32,
    pub low: i32,
    pub info: i32,
    pub total_checks: i32,
    pub elapsed_seconds: f64,
}

#[derive(SimpleObject, Clone)]
pub struct ScanStatusGql {
    pub state: ScanStateGql,
    pub scan_id: Option<ID>,
    pub current_phase: Option<String>,
    pub phase_progress: Vec<String>,
    pub findings: Vec<FindingGql>,
    pub stats: ScanStatsGql,
    pub error: Option<String>,
}

#[derive(SimpleObject, Clone)]
pub struct AuditReportGql {
    pub scan_id: ID,
    pub score: i32,
    pub platform: String,
    pub scan_date: String,
    pub scan_duration: f64,
    pub findings: Vec<FindingGql>,
    pub summary: String,
    pub stats: ScanStatsGql,
}

#[derive(SimpleObject, Clone)]
pub struct ChannelGql {
    pub id: ID,
    pub name: String,
    pub provider: LlmProviderGql,
    pub api_key_set: bool,
    pub base_url: String,
    pub model: String,
    pub context_window: i32,
}

#[derive(InputObject)]
pub struct ChannelInputGql {
    pub name: String,
    pub provider: String,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub context_window: Option<i32>,
}

#[derive(SimpleObject)]
pub struct AppConfigGql {
    pub channels: Vec<ChannelGql>,
    pub active_channel_id: Option<ID>,
    pub scan_depth: ScanDepthGql,
    pub detected_platform: String,
    pub telegram_configured: bool,
    pub schedule_enabled: bool,
    pub schedule_every_days: i32,
    pub schedule_time: String,
    pub schedule_next_run: Option<String>,

    // Deprecated single-channel view, kept for front-end backward compat.
    pub provider: LlmProviderGql,
    pub api_key_set: bool,
    pub base_url: Option<String>,
    pub model: String,
    pub context_window: i32,
}

#[derive(SimpleObject)]
pub struct StartScanResultGql {
    pub success: bool,
    pub scan_id: Option<ID>,
    pub error: Option<String>,
}

#[derive(SimpleObject)]
pub struct ExportResultGql {
    pub success: bool,
    pub download_url: Option<String>,
    pub error: Option<String>,
}

#[derive(InputObject)]
pub struct ConfigInputGql {
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub context_window: Option<i32>,
    pub scan_depth: Option<String>,
    pub telegram_token: Option<String>,
    pub telegram_chat_id: Option<String>,
}

impl From<&crate::config::Channel> for ChannelGql {
    fn from(c: &crate::config::Channel) -> Self {
        Self {
            id: c.id.clone().into(),
            name: c.name.clone(),
            provider: match c.provider {
                crate::config::LlmProviderType::Anthropic => LlmProviderGql::Anthropic,
                crate::config::LlmProviderType::OpenaiCompatible => {
                    LlmProviderGql::OpenaiCompatible
                }
                crate::config::LlmProviderType::ClaudeCodeSdk => LlmProviderGql::ClaudeCodeSdk,
            },
            api_key_set: !c.api_key.is_empty(),
            base_url: c.base_url.clone(),
            model: c.model.clone(),
            context_window: c.context_window as i32,
        }
    }
}

pub fn parse_provider(s: &str) -> crate::config::LlmProviderType {
    match s {
        "anthropic" => crate::config::LlmProviderType::Anthropic,
        "claude_code" | "claude_code_sdk" => crate::config::LlmProviderType::ClaudeCodeSdk,
        _ => crate::config::LlmProviderType::OpenaiCompatible,
    }
}

#[derive(InputObject)]
pub struct ScheduleInputGql {
    pub enabled: Option<bool>,
    pub every_days: Option<i32>,
    pub time: Option<String>,
    pub depth: Option<String>,
    pub prompt: Option<String>,
}

#[derive(SimpleObject, Clone)]
pub struct ScanUpdateGql {
    #[graphql(name = "type")]
    pub update_type: String,
    pub phase: Option<String>,
    pub finding: Option<FindingGql>,
    pub log_message: Option<String>,
    pub stats: Option<ScanStatsGql>,
}

impl From<&crate::findings::Finding> for FindingGql {
    fn from(f: &crate::findings::Finding) -> Self {
        Self {
            id: f.id.clone().into(),
            severity: f.severity.clone(),
            confidence: f.confidence.clone(),
            category: f.category.clone(),
            title: f.title.clone(),
            description: f.description.clone(),
            evidence: EvidenceGql {
                source_command: f.evidence.source_command.clone(),
                observed: f.evidence.observed.clone(),
                expected: f.evidence.expected.clone(),
                location: f.evidence.location.clone(),
            },
            references: f.references.clone(),
            recommendation: f.recommendation.clone(),
        }
    }
}

impl From<&crate::agent::ScanStats> for ScanStatsGql {
    fn from(s: &crate::agent::ScanStats) -> Self {
        Self {
            critical: s.critical,
            high: s.high,
            medium: s.medium,
            low: s.low,
            info: s.info,
            total_checks: s.total_checks,
            elapsed_seconds: s.elapsed_seconds,
        }
    }
}
