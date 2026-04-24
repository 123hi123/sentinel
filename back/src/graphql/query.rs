use super::types::*;
use crate::AppState;
use async_graphql::*;

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn scan_status(&self, ctx: &Context<'_>) -> Result<ScanStatusGql> {
        let state = ctx.data::<AppState>()?;
        let scan_state = state.scan_state.read().await;

        Ok(ScanStatusGql {
            state: scan_state.state,
            scan_id: scan_state.scan_id.clone().map(|s| s.into()),
            current_phase: scan_state.current_phase.clone(),
            phase_progress: scan_state.phase_progress.clone(),
            findings: scan_state.findings.iter().map(FindingGql::from).collect(),
            stats: ScanStatsGql::from(&scan_state.stats),
            error: scan_state.error.clone(),
        })
    }

    async fn report(&self, ctx: &Context<'_>) -> Result<Option<AuditReportGql>> {
        let state = ctx.data::<AppState>()?;
        let report = state.last_report.read().await;

        Ok(report.as_ref().map(|r| AuditReportGql {
            scan_id: r.scan_id.clone().into(),
            score: r.score,
            platform: r.platform.clone(),
            scan_date: r.scan_date.clone(),
            scan_duration: r.scan_duration,
            findings: r.findings.iter().map(FindingGql::from).collect(),
            summary: r.summary.clone(),
            stats: ScanStatsGql::from(&r.stats),
        }))
    }

    async fn config(&self, ctx: &Context<'_>) -> Result<AppConfigGql> {
        let state = ctx.data::<AppState>()?;
        let cfg = state.config.read().await;

        let depth = match cfg.scan_depth {
            crate::config::ScanDepth::Fast => ScanDepthGql::Quick,
            crate::config::ScanDepth::Standard => ScanDepthGql::Standard,
            crate::config::ScanDepth::Deep => ScanDepthGql::Deep,
        };

        let platform = format!("{}", os_info::get());

        let channels: Vec<ChannelGql> = cfg.channels.iter().map(ChannelGql::from).collect();

        let active = cfg.active_channel();
        let (provider, api_key_set, base_url, model, context_window) = match active {
            Some(ch) => {
                let prov = match ch.provider {
                    crate::config::LlmProviderType::Anthropic => LlmProviderGql::Anthropic,
                    crate::config::LlmProviderType::OpenaiCompatible => {
                        LlmProviderGql::OpenaiCompatible
                    }
                    crate::config::LlmProviderType::ClaudeCodeSdk => LlmProviderGql::ClaudeCodeSdk,
                };
                (
                    prov,
                    !ch.api_key.is_empty(),
                    if ch.base_url.is_empty() {
                        None
                    } else {
                        Some(ch.base_url.clone())
                    },
                    ch.model.clone(),
                    ch.context_window as i32,
                )
            }
            None => (
                LlmProviderGql::OpenaiCompatible,
                false,
                None,
                String::new(),
                0,
            ),
        };

        Ok(AppConfigGql {
            channels,
            active_channel_id: cfg.active_channel_id.clone().map(Into::into),
            scan_depth: depth,
            detected_platform: platform,
            telegram_configured: !cfg.telegram_token.is_empty() && !cfg.telegram_chat_id.is_empty(),
            schedule_enabled: cfg.schedule.enabled,
            schedule_every_days: cfg.schedule.every_days as i32,
            schedule_time: cfg.schedule.time.clone(),
            schedule_next_run: cfg.schedule.next_run.clone(),
            provider,
            api_key_set,
            base_url,
            model,
            context_window,
        })
    }

    async fn scan_updates(&self, ctx: &Context<'_>) -> Result<Vec<ScanUpdateGql>> {
        let state = ctx.data::<AppState>()?;
        let updates = state.scan_updates.read().await;
        Ok(updates.clone())
    }
}
