use crate::agent::AuditReport;
use reqwest::Client;
use serde_json::json;
use tracing::info;

pub struct TelegramNotifier {
    client: Client,
    token: String,
    chat_id: String,
}

impl TelegramNotifier {
    pub fn new(token: &str, chat_id: &str) -> Self {
        Self {
            client: Client::new(),
            token: token.to_string(),
            chat_id: chat_id.to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.token.is_empty() && !self.chat_id.is_empty()
    }

    pub async fn send_message(&self, text: &str) -> anyhow::Result<()> {
        if !self.is_configured() {
            anyhow::bail!("Telegram not configured");
        }

        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.token);

        let resp = self
            .client
            .post(&url)
            .json(&json!({
                "chat_id": self.chat_id,
                "text": text,
                "parse_mode": "HTML",
            }))
            .send()
            .await?;

        if !resp.status().is_success() {
            let err = resp.text().await?;
            anyhow::bail!("Telegram API error: {}", err);
        }

        info!("Telegram message sent to chat_id={}", self.chat_id);
        Ok(())
    }

    pub async fn send_report(&self, report: &AuditReport) -> anyhow::Result<()> {
        let severity_emoji = |s: &str| match s {
            "critical" => "🔴",
            "high" => "🟠",
            "medium" => "🟡",
            "low" => "🟢",
            _ => "🔵",
        };

        let score_emoji = if report.score >= 80 {
            "✅"
        } else if report.score >= 60 {
            "⚠️"
        } else if report.score >= 40 {
            "🟠"
        } else {
            "🔴"
        };

        let mut msg = format!(
            "🛡 <b>Sentinel 安全審計報告</b>\n\n\
             {score_emoji} 安全評分: <b>{}/100</b>\n\
             📋 平台: {}\n\
             ⏱ 耗時: {:.1}s\n\
             📅 {}\n\n",
            report.score, report.platform, report.scan_duration, report.scan_date,
        );

        msg.push_str(&format!(
            "📊 <b>發現統計</b>\n\
             🔴 嚴重: {} | 🟠 高危: {} | 🟡 中等: {} | 🟢 低: {}\n\n",
            report.stats.critical, report.stats.high, report.stats.medium, report.stats.low,
        ));

        if !report.findings.is_empty() {
            msg.push_str("📝 <b>發現項目</b>\n");
            for (i, f) in report.findings.iter().take(10).enumerate() {
                msg.push_str(&format!(
                    "{}. {} <b>{}</b>\n   {}\n",
                    i + 1,
                    severity_emoji(&f.severity),
                    html_escape(&f.title),
                    html_escape(&truncate(&f.description, 80)),
                ));
            }

            if report.findings.len() > 10 {
                msg.push_str(&format!("\n...及其他 {} 項\n", report.findings.len() - 10));
            }
        }

        msg.push_str(&format!(
            "\n💡 <b>摘要</b>\n{}",
            html_escape(&report.summary)
        ));

        // Telegram has 4096 char limit
        if msg.len() > 4000 {
            msg.truncate(3990);
            msg.push_str("...");
        }

        self.send_message(&msg).await
    }

    pub async fn test_connection(&self) -> anyhow::Result<String> {
        if !self.is_configured() {
            anyhow::bail!("Telegram not configured");
        }

        self.send_message("🛡 Sentinel 測試訊息 — 連線成功！")
            .await?;
        Ok("測試訊息已發送".into())
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut result: String = s.chars().take(max).collect();
        result.push_str("...");
        result
    }
}
