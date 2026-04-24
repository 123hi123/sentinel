use crate::agent::orchestrator::Orchestrator;
use crate::agent::ScanUpdate;
use crate::config::{AppConfig, SharedConfig};
use crate::telegram::TelegramNotifier;
use chrono::Local;
use tokio::sync::broadcast;
use tracing::{info, warn};

pub async fn run_scheduler(config: SharedConfig, update_tx: broadcast::Sender<ScanUpdate>) {
    info!("Scheduler started");

    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(30)).await;

        let cfg = config.read().await.clone();

        if !cfg.schedule.enabled {
            continue;
        }

        let Some(active) = cfg.active_channel().cloned() else {
            continue;
        };

        if active.api_key.is_empty() || active.base_url.is_empty() {
            continue;
        }

        let now = Local::now();
        let should_run = check_should_run(&cfg, &now);

        if !should_run {
            continue;
        }

        info!("Scheduled scan triggered at {}", now);

        let orchestrator = Orchestrator::new(
            &active.provider,
            &active.base_url,
            &active.api_key,
            &active.model,
            update_tx.clone(),
        );

        let prompt = if cfg.schedule.prompt.is_empty() {
            "完整系統安全審計（定期排程掃描）"
        } else {
            &cfg.schedule.prompt
        };

        match orchestrator.run_audit(cfg.schedule.depth, prompt).await {
            Ok(report) => {
                info!(
                    "Scheduled scan complete: {} findings, score={}",
                    report.findings.len(),
                    report.score
                );

                // Send Telegram notification
                let notifier = TelegramNotifier::new(&cfg.telegram_token, &cfg.telegram_chat_id);
                if notifier.is_configured() {
                    if let Err(e) = notifier.send_report(&report).await {
                        warn!("Failed to send Telegram notification: {}", e);
                    }
                }

                // Update next run time
                let next = compute_next_run(cfg.schedule.every_days, &cfg.schedule.time);
                let mut cfg_write = config.write().await;
                cfg_write.schedule.next_run = Some(next);
                cfg_write.save().ok();
            }
            Err(e) => {
                warn!("Scheduled scan failed: {}", e);
                let notifier = TelegramNotifier::new(&cfg.telegram_token, &cfg.telegram_chat_id);
                if notifier.is_configured() {
                    let _ = notifier
                        .send_message(&format!("🛡 Sentinel 定期掃描失敗\n\n錯誤: {}", e))
                        .await;
                }
            }
        }

        // After running, update next_run to prevent re-triggering
        let next = compute_next_run(cfg.schedule.every_days, &cfg.schedule.time);
        let mut cfg_write = config.write().await;
        cfg_write.schedule.next_run = Some(next);
        cfg_write.save().ok();
    }
}

fn check_should_run(cfg: &AppConfig, now: &chrono::DateTime<Local>) -> bool {
    if let Some(next_run_str) = &cfg.schedule.next_run {
        if let Ok(next_run) = chrono::DateTime::parse_from_rfc3339(next_run_str) {
            let next_local = next_run.with_timezone(&Local);
            return now >= &next_local;
        }

        // Try parsing as naive datetime
        if let Ok(next_naive) =
            chrono::NaiveDateTime::parse_from_str(next_run_str, "%Y-%m-%dT%H:%M:%S")
        {
            let next_local = next_naive.and_local_timezone(Local).single();
            if let Some(next) = next_local {
                return now >= &next;
            }
        }
    }

    // No next_run set - compute one and save it
    false
}

pub fn compute_next_run(every_days: u32, time_str: &str) -> String {
    let parts: Vec<&str> = time_str.split(':').collect();
    let hour: u32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(9);
    let minute: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);

    let now = Local::now();
    let today_target = now
        .date_naive()
        .and_hms_opt(hour, minute, 0)
        .unwrap()
        .and_local_timezone(Local)
        .single();

    let next = if let Some(target) = today_target {
        if target > now {
            target
        } else {
            target + chrono::Duration::days(every_days as i64)
        }
    } else {
        now + chrono::Duration::days(every_days as i64)
    };

    next.to_rfc3339()
}
