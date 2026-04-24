use crate::llm::{FunctionDef, ToolDefinition};
use serde_json::json;

pub struct ToolRegistry {
    tools: Vec<ToolDefinition>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        let tools = vec![
            make_tool("system_info", "取得作業系統版本、核心版本、主機名稱、CPU、記憶體等系統基本資訊", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("scan_open_ports", "掃描所有監聽中的 TCP/UDP port 及對應的 process 資訊", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_firewall", "檢查防火牆狀態和規則（nftables/iptables/ufw/firewalld）", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("audit_ssh_config", "完整分析 SSH daemon 設定", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("list_users", "列出所有使用者帳戶、權限與密碼狀態", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_sudo_config", "分析 sudoers 設定", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("scan_suid_files", "掃描所有具有 SUID/SGID 位元的檔案", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("audit_packages", "查詢已安裝套件的真實 CVE 漏洞。透過 OSV (Google Open Source Vulnerabilities) API 和 arch-audit 交叉比對，回傳確認存在的 CVE 編號、CVSS 分數、嚴重等級和修復版本。只標記有已知漏洞的套件，不會建議無漏洞的套件更新。", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_kernel_params", "檢查 sysctl 安全相關參數", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_boot_security", "檢查 Secure Boot / UEFI 狀態", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_disk_encrypt", "檢查磁碟加密狀態（LUKS）", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("scan_persistence", "掃描所有自啟動項目（systemd/cron/timers）", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_file_integrity", "驗證系統套件完整性", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("audit_sensitive_files", "掃描敏感檔案暴露（SSH keys, API keys, passwords）", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_dns_config", "檢查 DNS 設定安全性", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
            make_tool("check_log_config", "檢查日誌設定與審計服務狀態", json!({
                "type": "object",
                "properties": {},
                "required": []
            })),
        ];

        Self { tools }
    }

    pub fn definitions(&self) -> &[ToolDefinition] {
        &self.tools
    }

    pub fn tool_names(&self) -> Vec<String> {
        self.tools.iter().map(|t| t.function.name.clone()).collect()
    }

    pub fn has_tool(&self, name: &str) -> bool {
        self.tools.iter().any(|t| t.function.name == name)
    }
}

fn make_tool(name: &str, desc: &str, params: serde_json::Value) -> ToolDefinition {
    ToolDefinition {
        tool_type: "function".to_string(),
        function: FunctionDef {
            name: name.to_string(),
            description: desc.to_string(),
            parameters: params,
        },
    }
}
