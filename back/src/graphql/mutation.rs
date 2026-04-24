use super::types::*;
use crate::agent::orchestrator::Orchestrator;
use crate::config::{Channel, ScanDepth};
use crate::llm::ChatMessage;
use crate::scheduler::compute_next_run;
use crate::telegram::TelegramNotifier;
use crate::AppState;
use async_graphql::*;
use tracing::info;

pub struct MutationRoot;

#[Object]
impl MutationRoot {
    async fn start_scan(
        &self,
        ctx: &Context<'_>,
        depth: ScanDepthGql,
        prompt: Option<String>,
    ) -> Result<StartScanResultGql> {
        let state = ctx.data::<AppState>()?;

        // Check if already scanning
        {
            let scan_state = state.scan_state.read().await;
            if scan_state.state == ScanStateGql::Scanning {
                return Ok(StartScanResultGql {
                    success: false,
                    scan_id: None,
                    error: Some("掃描已在進行中".into()),
                });
            }
        }

        let cfg = state.config.read().await.clone();
        let Some(active) = cfg.active_channel().cloned() else {
            return Ok(StartScanResultGql {
                success: false,
                scan_id: None,
                error: Some("尚未啟用任何渠道，請先到設定中新增並啟用一個渠道".into()),
            });
        };

        if active.api_key.is_empty() || active.base_url.is_empty() {
            return Ok(StartScanResultGql {
                success: false,
                scan_id: None,
                error: Some("目前啟用的渠道缺少 API Key 或 Base URL".into()),
            });
        }

        let scan_id = uuid::Uuid::new_v4().to_string();

        // Reset state
        {
            let mut ss = state.scan_state.write().await;
            ss.state = ScanStateGql::Scanning;
            ss.scan_id = Some(scan_id.clone());
            ss.current_phase = Some("recon".into());
            ss.phase_progress = vec![];
            ss.findings = vec![];
            ss.stats = Default::default();
            ss.error = None;
        }
        {
            let mut updates = state.scan_updates.write().await;
            updates.clear();
        }

        let depth_internal = match depth {
            ScanDepthGql::Quick => ScanDepth::Fast,
            ScanDepthGql::Standard => ScanDepth::Standard,
            ScanDepthGql::Deep => ScanDepth::Deep,
        };

        let prompt_str = prompt.unwrap_or_default();
        let state_clone = state.clone();
        let update_tx = state.update_tx.clone();
        let mut update_rx = update_tx.subscribe();

        // Spawn update listener
        let state_for_listener = state_clone.clone();
        tokio::spawn(async move {
            while let Ok(update) = update_rx.recv().await {
                // Update scan state
                let mut ss = state_for_listener.scan_state.write().await;
                if let Some(phase) = &update.phase {
                    if update.update_type == "PHASE_CHANGE" {
                        ss.current_phase = Some(phase.clone());
                        if !ss.phase_progress.contains(phase) {
                            ss.phase_progress.push(phase.clone());
                        }
                    }
                }
                if let Some(finding) = &update.finding {
                    ss.findings.push(finding.clone());
                }
                if let Some(stats) = &update.stats {
                    ss.stats = stats.clone();
                }
                if update.update_type == "COMPLETE" {
                    ss.state = ScanStateGql::Completed;
                }
                if update.update_type == "ERROR" {
                    ss.state = ScanStateGql::Error;
                    ss.error = update.log_message.clone();
                }
                drop(ss);

                // Store update for polling
                let mut updates = state_for_listener.scan_updates.write().await;
                let gql_update = ScanUpdateGql {
                    update_type: update.update_type.clone(),
                    phase: update.phase.clone(),
                    finding: update.finding.as_ref().map(FindingGql::from),
                    log_message: update.log_message.clone(),
                    stats: update.stats.as_ref().map(ScanStatsGql::from),
                };
                updates.push(gql_update);
                // Keep last 200
                if updates.len() > 200 {
                    let drain_to = updates.len() - 200;
                    updates.drain(0..drain_to);
                }
            }
        });

        // Spawn the actual scan
        tokio::spawn(async move {
            let orchestrator = Orchestrator::new(
                &active.provider,
                &active.base_url,
                &active.api_key,
                &active.model,
                update_tx,
            );

            match orchestrator.run_audit(depth_internal, &prompt_str).await {
                Ok(report) => {
                    info!("Scan complete: {} findings", report.findings.len());
                    *state_clone.last_report.write().await = Some(report.clone());

                    let mut ss = state_clone.scan_state.write().await;
                    ss.state = ScanStateGql::Completed;
                    ss.findings = report.findings.clone();
                    ss.stats = report.stats.clone();

                    // Send Telegram if configured
                    let cfg = state_clone.config.read().await;
                    let notifier =
                        TelegramNotifier::new(&cfg.telegram_token, &cfg.telegram_chat_id);
                    if notifier.is_configured() {
                        if let Err(e) = notifier.send_report(&report).await {
                            tracing::warn!("Telegram notification failed: {}", e);
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Scan failed: {}", e);
                    let mut ss = state_clone.scan_state.write().await;
                    ss.state = ScanStateGql::Error;
                    ss.error = Some(format!("{}", e));
                }
            }
        });

        Ok(StartScanResultGql {
            success: true,
            scan_id: Some(scan_id.into()),
            error: None,
        })
    }

    async fn stop_scan(&self, ctx: &Context<'_>) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let mut ss = state.scan_state.write().await;
        ss.state = ScanStateGql::Idle;
        ss.scan_id = None;
        Ok(true)
    }

    /// Kept for backward compat — updates non-channel fields (scan_depth, telegram),
    /// plus if provider/apiKey/baseUrl/model are given it writes them to the active
    /// channel (creating one if none exists yet).
    async fn update_config(&self, ctx: &Context<'_>, input: ConfigInputGql) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let mut cfg = state.config.write().await;

        if let Some(depth) = &input.scan_depth {
            cfg.scan_depth = match depth.as_str() {
                "fast" => ScanDepth::Fast,
                "deep" => ScanDepth::Deep,
                _ => ScanDepth::Standard,
            };
        }
        if let Some(token) = &input.telegram_token {
            cfg.telegram_token = token.clone();
        }
        if let Some(chat_id) = &input.telegram_chat_id {
            cfg.telegram_chat_id = chat_id.clone();
        }

        let any_channel_field = input.provider.is_some()
            || input.api_key.is_some()
            || input.base_url.is_some()
            || input.model.is_some()
            || input.context_window.is_some();

        if any_channel_field {
            if cfg.active_channel_id.is_none() || cfg.channels.is_empty() {
                let ch = Channel {
                    id: Channel::new_id(),
                    name: "預設渠道".into(),
                    provider: parse_provider(input.provider.as_deref().unwrap_or("openai")),
                    api_key: input.api_key.clone().unwrap_or_default(),
                    base_url: input.base_url.clone().unwrap_or_default(),
                    model: input.model.clone().unwrap_or_else(|| "gpt-4o".into()),
                    context_window: input.context_window.map(|c| c as usize).unwrap_or(200_000),
                };
                cfg.active_channel_id = Some(ch.id.clone());
                cfg.channels.push(ch);
            } else if let Some(id) = cfg.active_channel_id.clone() {
                if let Some(ch) = cfg.channels.iter_mut().find(|c| c.id == id) {
                    if let Some(p) = &input.provider {
                        ch.provider = parse_provider(p);
                    }
                    if let Some(k) = &input.api_key {
                        ch.api_key = k.clone();
                    }
                    if let Some(u) = &input.base_url {
                        ch.base_url = u.clone();
                    }
                    if let Some(m) = &input.model {
                        ch.model = m.clone();
                    }
                    if let Some(cw) = input.context_window {
                        ch.context_window = cw as usize;
                    }
                }
            }
        }

        cfg.save().ok();
        Ok(true)
    }

    async fn add_channel(&self, ctx: &Context<'_>, input: ChannelInputGql) -> Result<ID> {
        let state = ctx.data::<AppState>()?;
        let mut cfg = state.config.write().await;
        let ch = Channel {
            id: Channel::new_id(),
            name: input.name,
            provider: parse_provider(&input.provider),
            api_key: input.api_key,
            base_url: input.base_url,
            model: input.model,
            context_window: input.context_window.map(|c| c as usize).unwrap_or(200_000),
        };
        let id = ch.id.clone();
        if cfg.active_channel_id.is_none() {
            cfg.active_channel_id = Some(id.clone());
        }
        cfg.channels.push(ch);
        cfg.save().ok();
        Ok(id.into())
    }

    async fn update_channel(
        &self,
        ctx: &Context<'_>,
        id: ID,
        input: ChannelInputGql,
    ) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let mut cfg = state.config.write().await;
        let id_str = id.to_string();
        let Some(ch) = cfg.channels.iter_mut().find(|c| c.id == id_str) else {
            return Ok(false);
        };
        ch.name = input.name;
        ch.provider = parse_provider(&input.provider);
        // Don't overwrite api_key with empty string — treat empty as "no change"
        if !input.api_key.is_empty() {
            ch.api_key = input.api_key;
        }
        ch.base_url = input.base_url;
        ch.model = input.model;
        if let Some(cw) = input.context_window {
            ch.context_window = cw as usize;
        }
        cfg.save().ok();
        Ok(true)
    }

    async fn delete_channel(&self, ctx: &Context<'_>, id: ID) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let mut cfg = state.config.write().await;
        let id_str = id.to_string();
        let before = cfg.channels.len();
        cfg.channels.retain(|c| c.id != id_str);
        if cfg.active_channel_id.as_deref() == Some(id_str.as_str()) {
            cfg.active_channel_id = cfg.channels.first().map(|c| c.id.clone());
        }
        cfg.save().ok();
        Ok(before != cfg.channels.len())
    }

    async fn set_active_channel(&self, ctx: &Context<'_>, id: ID) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let mut cfg = state.config.write().await;
        let id_str = id.to_string();
        if cfg.channels.iter().any(|c| c.id == id_str) {
            cfg.active_channel_id = Some(id_str);
            cfg.save().ok();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn update_schedule(&self, ctx: &Context<'_>, input: ScheduleInputGql) -> Result<bool> {
        let state = ctx.data::<AppState>()?;
        let mut cfg = state.config.write().await;

        if let Some(enabled) = input.enabled {
            cfg.schedule.enabled = enabled;
        }
        if let Some(days) = input.every_days {
            cfg.schedule.every_days = days.max(1) as u32;
        }
        if let Some(time) = &input.time {
            cfg.schedule.time = time.clone();
        }
        if let Some(depth) = &input.depth {
            cfg.schedule.depth = match depth.as_str() {
                "fast" => ScanDepth::Fast,
                "deep" => ScanDepth::Deep,
                _ => ScanDepth::Standard,
            };
        }
        if let Some(prompt) = &input.prompt {
            cfg.schedule.prompt = prompt.clone();
        }

        // Compute next run
        if cfg.schedule.enabled {
            cfg.schedule.next_run = Some(compute_next_run(
                cfg.schedule.every_days,
                &cfg.schedule.time,
            ));
        }

        cfg.save().ok();
        Ok(true)
    }

    async fn test_telegram(&self, ctx: &Context<'_>) -> Result<String> {
        let state = ctx.data::<AppState>()?;
        let cfg = state.config.read().await;

        let notifier = TelegramNotifier::new(&cfg.telegram_token, &cfg.telegram_chat_id);
        match notifier.test_connection().await {
            Ok(msg) => Ok(msg),
            Err(e) => Ok(format!("失敗: {}", e)),
        }
    }

    async fn ask_question(
        &self,
        ctx: &Context<'_>,
        question: String,
        report_context: String,
    ) -> Result<String> {
        let state = ctx.data::<AppState>()?;
        let cfg = state.config.read().await;

        let Some(active) = cfg.active_channel() else {
            return Ok("尚未啟用任何渠道，請先到設定中新增並啟用一個渠道。".into());
        };
        if active.api_key.is_empty() || active.base_url.is_empty() {
            return Ok("目前啟用的渠道缺少 API Key 或 Base URL。".into());
        }

        let client = crate::llm::LlmClient::build(
            &active.provider,
            &active.base_url,
            &active.api_key,
            &active.model,
        );

        let system = format!(
            "你是 Sentinel 安全審計助手。使用者正在查看一份安全審計報告，請根據報告內容回答問題。\n\
             請用繁體中文回答。回答要簡潔、實用、針對問題本身。\n\
             如果問題涉及修復建議，請給出具體的指令。\n\
             如果使用者問的是報告中某個特定 finding，請針對那個 finding 回答。\n\n\
             以下是報告摘要：\n{}",
            report_context
        );

        let messages = vec![ChatMessage {
            role: "user".into(),
            content: serde_json::Value::String(question),
            tool_calls: None,
            tool_call_id: None,
        }];

        match client.chat(&system, &messages, &[]).await {
            Ok(resp) => Ok(resp
                .content
                .unwrap_or_else(|| "抱歉，我無法回答這個問題。".into())),
            Err(e) => Ok(format!("LLM 回應失敗：{}", e)),
        }
    }

    async fn export_report(
        &self,
        ctx: &Context<'_>,
        format: ExportFormatGql,
    ) -> Result<ExportResultGql> {
        let state = ctx.data::<AppState>()?;
        let report = state.last_report.read().await;

        match report.as_ref() {
            None => Ok(ExportResultGql {
                success: false,
                download_url: None,
                error: Some("沒有可匯出的報告".into()),
            }),
            Some(r) => {
                let filename = match format {
                    ExportFormatGql::Json => {
                        let path = format!("data/export-{}.json", r.scan_id);
                        let data = serde_json::to_string_pretty(r)?;
                        std::fs::write(&path, data)?;
                        path
                    }
                    _ => {
                        let path = format!("data/export-{}.json", r.scan_id);
                        let data = serde_json::to_string_pretty(r)?;
                        std::fs::write(&path, data)?;
                        path
                    }
                };

                Ok(ExportResultGql {
                    success: true,
                    download_url: Some(format!("/exports/{}", filename)),
                    error: None,
                })
            }
        }
    }
}
