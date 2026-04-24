use super::sanitizer::{OutputSanitizer, SanitizedOutput};
use tokio::process::Command;

pub struct ToolExecutor {
    blocked_patterns: Vec<String>,
}

impl ToolExecutor {
    pub fn new() -> Self {
        let blocked = vec![
            "rm ",
            "mv ",
            "cp ",
            "chmod ",
            "chown ",
            "sysctl -w",
            "iptables -A",
            "iptables -I",
            "iptables -D",
            "iptables -F",
            "systemctl enable",
            "systemctl disable",
            "systemctl start",
            "systemctl stop",
            "systemctl restart",
            "systemctl mask",
            "useradd",
            "userdel",
            "usermod",
            "tee ",
            "dd ",
            "mkfs",
            "mount ",
            "> ",
            ">> ",
            "defaults write",
            "csrutil disable",
            "spctl --master-disable",
            "launchctl load",
            "launchctl unload",
            "curl|",
            "wget|",
            "eval ",
            "exec ",
            "python -c",
            "ruby -e",
            "perl -e",
        ];
        Self {
            blocked_patterns: blocked.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn is_blocked(&self, cmd: &str) -> bool {
        let lower = cmd.to_lowercase();
        self.blocked_patterns.iter().any(|p| {
            let pat = p.to_lowercase();
            // Match at word boundaries: pattern must appear as a command, not inside a path
            // e.g., "passwd" should block "passwd joe" but not "cat /etc/passwd"
            lower
                .split(|c: char| c == '|' || c == ';' || c == '&')
                .any(|segment| {
                    let segment = segment.trim();
                    segment.starts_with(&pat)
                        || segment.contains(&format!(" {}", pat))
                        || (pat.contains(' ') && segment.contains(&pat))
                })
        })
    }

    pub async fn execute(
        &self,
        tool_name: &str,
        _args: &serde_json::Value,
    ) -> anyhow::Result<SanitizedOutput> {
        // Special handling for audit_packages — uses real CVE lookup
        if tool_name == "audit_packages" {
            let cve_output = super::cve::run_cve_audit().await;
            return Ok(OutputSanitizer::sanitize(&cve_output));
        }

        let cmds = self.get_commands(tool_name);
        if cmds.is_empty() {
            anyhow::bail!("Unknown tool: {}", tool_name);
        }

        let mut results = Vec::new();

        for cmd in &cmds {
            if self.is_blocked(cmd) {
                anyhow::bail!("Blocked: command '{}' contains forbidden pattern", cmd);
            }

            let output = Command::new("sh").arg("-c").arg(cmd).output().await;

            match output {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout).to_string();
                    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
                    results.push(format!(
                        "$ {}\n{}{}",
                        cmd,
                        if stdout.is_empty() {
                            String::new()
                        } else {
                            stdout
                        },
                        if stderr.is_empty() {
                            String::new()
                        } else {
                            format!("[stderr] {}", stderr)
                        },
                    ));
                }
                Err(e) => {
                    results.push(format!("$ {}\n[error] {}", cmd, e));
                }
            }
        }

        let combined = results.join("\n---\n");
        Ok(OutputSanitizer::sanitize(&combined))
    }

    fn get_commands(&self, tool_name: &str) -> Vec<String> {
        match tool_name {
            "system_info" => vec![
                "uname -a".into(),
                "cat /etc/os-release 2>/dev/null || sw_vers 2>/dev/null".into(),
                "hostname".into(),
                "uptime".into(),
                "nproc 2>/dev/null; free -h 2>/dev/null".into(),
            ],
            "scan_open_ports" => vec![
                "ss -tulpn 2>/dev/null || netstat -tulpn 2>/dev/null".into(),
            ],
            "check_firewall" => vec![
                "systemctl is-active nftables 2>/dev/null; systemctl is-active iptables 2>/dev/null; systemctl is-active ufw 2>/dev/null; systemctl is-active firewalld 2>/dev/null".into(),
                "nft list ruleset 2>/dev/null || iptables -L -n 2>/dev/null || ufw status 2>/dev/null".into(),
            ],
            "audit_ssh_config" => vec![
                "sshd -T 2>/dev/null || cat /etc/ssh/sshd_config 2>/dev/null".into(),
                "systemctl is-active sshd 2>/dev/null || systemctl is-active ssh 2>/dev/null".into(),
            ],
            "list_users" => vec![
                "cat /etc/passwd".into(),
                "cat /etc/shadow 2>/dev/null || echo '[no access to shadow]'".into(),
                "who 2>/dev/null".into(),
                "lastlog 2>/dev/null | head -30".into(),
            ],
            "check_sudo_config" => vec![
                "cat /etc/sudoers 2>/dev/null || echo '[no access]'".into(),
                "ls /etc/sudoers.d/ 2>/dev/null".into(),
            ],
            "scan_suid_files" => vec![
                "find / -xdev -perm -4000 -type f 2>/dev/null | head -50".into(),
                "find / -xdev -perm -2000 -type f 2>/dev/null | head -50".into(),
            ],
            "audit_packages" => vec![
                "pacman -Qu 2>/dev/null || apt list --upgradable 2>/dev/null || dnf check-update 2>/dev/null".into(),
                "arch-audit 2>/dev/null || echo '[arch-audit not installed]'".into(),
            ],
            "check_kernel_params" => vec![
                "sysctl kernel.randomize_va_space kernel.kptr_restrict kernel.dmesg_restrict kernel.yama.ptrace_scope net.ipv4.conf.all.rp_filter net.ipv4.tcp_syncookies net.ipv4.conf.all.accept_redirects net.ipv6.conf.all.accept_redirects 2>/dev/null".into(),
            ],
            "check_boot_security" => vec![
                "mokutil --sb-state 2>/dev/null || echo '[mokutil not available]'".into(),
                "efibootmgr 2>/dev/null || echo '[not UEFI or efibootmgr not installed]'".into(),
            ],
            "check_disk_encrypt" => vec![
                "lsblk -o NAME,FSTYPE,MOUNTPOINT,SIZE 2>/dev/null".into(),
                "dmsetup status 2>/dev/null || echo '[no dm devices]'".into(),
            ],
            "scan_persistence" => vec![
                "systemctl list-unit-files --type=service --state=enabled 2>/dev/null | head -40".into(),
                "systemctl list-timers --all 2>/dev/null".into(),
                "crontab -l 2>/dev/null || echo '[no user crontab]'".into(),
                "ls /etc/cron.d/ 2>/dev/null".into(),
            ],
            "check_file_integrity" => vec![
                "pacman -Qkk 2>/dev/null | grep -v '0 altered' | head -20 || dpkg --verify 2>/dev/null | head -20 || echo '[integrity check not available]'".into(),
            ],
            "audit_sensitive_files" => vec![
                "find /home -name 'id_rsa' -o -name 'id_ed25519' -o -name '*.pem' -o -name '.env' 2>/dev/null | head -20".into(),
                "find /home -name '.ssh' -type d -exec ls -la {} \\; 2>/dev/null | head -30".into(),
            ],
            "check_dns_config" => vec![
                "cat /etc/resolv.conf 2>/dev/null".into(),
                "resolvectl status 2>/dev/null || systemd-resolve --status 2>/dev/null || echo '[systemd-resolved not active]'".into(),
            ],
            "check_log_config" => vec![
                "systemctl is-active auditd 2>/dev/null".into(),
                "systemctl is-active systemd-journald 2>/dev/null".into(),
                "journalctl --disk-usage 2>/dev/null".into(),
            ],
            _ => vec![],
        }
    }
}
