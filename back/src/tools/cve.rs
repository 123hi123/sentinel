use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::process::Command;
use tracing::{info, warn};

const OSV_BATCH_URL: &str = "https://api.osv.dev/v1/querybatch";
const OSV_VULN_URL: &str = "https://api.osv.dev/v1/vulns";

#[derive(Debug, Clone, Serialize)]
pub struct CveResult {
    pub package: String,
    pub installed_version: String,
    pub vulnerabilities: Vec<VulnEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VulnEntry {
    pub id: String,
    pub aliases: Vec<String>,
    pub summary: String,
    pub severity: String,
    pub cvss_score: Option<f64>,
    pub fixed_version: Option<String>,
    pub published: Option<String>,
    pub reference_urls: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct OsvBatchResponse {
    results: Vec<OsvBatchResult>,
}

#[derive(Debug, Deserialize)]
struct OsvBatchResult {
    vulns: Option<Vec<OsvVuln>>,
}

#[derive(Debug, Deserialize)]
struct OsvVuln {
    id: Option<String>,
    aliases: Option<Vec<String>>,
    summary: Option<String>,
    details: Option<String>,
    severity: Option<Vec<OsvSeverity>>,
    affected: Option<Vec<OsvAffected>>,
    published: Option<String>,
    references: Option<Vec<OsvReference>>,
}

#[derive(Debug, Deserialize)]
struct OsvSeverity {
    #[serde(rename = "type")]
    severity_type: Option<String>,
    score: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OsvAffected {
    ranges: Option<Vec<OsvRange>>,
}

#[derive(Debug, Deserialize)]
struct OsvRange {
    #[serde(rename = "type")]
    range_type: Option<String>,
    events: Option<Vec<OsvEvent>>,
}

#[derive(Debug, Deserialize)]
struct OsvEvent {
    introduced: Option<String>,
    fixed: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OsvReference {
    #[serde(rename = "type")]
    ref_type: Option<String>,
    url: Option<String>,
}

#[derive(Debug, Clone)]
struct InstalledPackage {
    name: String,
    version: String,
}

pub async fn run_cve_audit() -> String {
    let client = Client::new();

    let packages = get_installed_packages().await;
    if packages.is_empty() {
        return "{ \"error\": \"無法取得已安裝套件列表\" }".into();
    }

    let total_packages = packages.len();
    info!("CVE audit: checking {} installed packages", total_packages);

    // Step 1: arch-audit for Arch-specific advisories
    let arch_audit_results = run_arch_audit().await;

    // Step 2: query OSV for security-critical packages
    let critical_packages = filter_critical_packages(&packages);
    info!(
        "CVE audit: querying OSV for {} critical packages",
        critical_packages.len()
    );

    let osv_results = query_osv_batch(&client, &critical_packages).await;

    // Step 3: if arch-audit found CVE IDs, look up details from OSV
    let arch_cve_details = if !arch_audit_results.is_empty() {
        lookup_cve_details(&client, &arch_audit_results).await
    } else {
        vec![]
    };

    // Combine results
    let mut all_results: Vec<CveResult> = vec![];
    let mut seen_cves: std::collections::HashSet<String> = std::collections::HashSet::new();

    // Add OSV results
    for r in osv_results {
        for v in &r.vulnerabilities {
            seen_cves.insert(v.id.clone());
            for a in &v.aliases {
                seen_cves.insert(a.clone());
            }
        }
        if !r.vulnerabilities.is_empty() {
            all_results.push(r);
        }
    }

    // Add arch-audit results (deduplicated)
    for r in arch_cve_details {
        let new_vulns: Vec<VulnEntry> = r
            .vulnerabilities
            .into_iter()
            .filter(|v| !seen_cves.contains(&v.id))
            .collect();
        if !new_vulns.is_empty() {
            all_results.push(CveResult {
                package: r.package,
                installed_version: r.installed_version,
                vulnerabilities: new_vulns,
            });
        }
    }

    // Build output
    let total_vulns: usize = all_results.iter().map(|r| r.vulnerabilities.len()).sum();
    let critical_count = all_results
        .iter()
        .flat_map(|r| &r.vulnerabilities)
        .filter(|v| v.severity == "CRITICAL" || v.cvss_score.map(|s| s >= 9.0).unwrap_or(false))
        .count();
    let high_count = all_results
        .iter()
        .flat_map(|r| &r.vulnerabilities)
        .filter(|v| {
            v.severity == "HIGH" || v.cvss_score.map(|s| s >= 7.0 && s < 9.0).unwrap_or(false)
        })
        .count();

    let output = serde_json::json!({
        "scan_summary": {
            "total_packages_scanned": total_packages,
            "critical_packages_checked_osv": critical_packages.len(),
            "total_vulnerabilities_found": total_vulns,
            "critical_severity": critical_count,
            "high_severity": high_count,
            "data_sources": ["OSV (Google Open Source Vulnerabilities)", "arch-audit (Arch Linux Security Advisories)"],
        },
        "vulnerable_packages": all_results,
        "note": "只有確認存在已知 CVE 的套件才會列出。無漏洞的套件不需要緊急更新。"
    });

    serde_json::to_string_pretty(&output).unwrap_or_else(|_| "{}".into())
}

async fn get_installed_packages() -> Vec<InstalledPackage> {
    // Try pacman (Arch/EndeavourOS)
    if let Ok(output) = Command::new("pacman").arg("-Q").output().await {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            return text
                .lines()
                .filter_map(|line| {
                    let parts: Vec<&str> = line.splitn(2, ' ').collect();
                    if parts.len() == 2 {
                        Some(InstalledPackage {
                            name: parts[0].to_string(),
                            version: parts[1].to_string(),
                        })
                    } else {
                        None
                    }
                })
                .collect();
        }
    }

    // Try dpkg (Debian/Ubuntu)
    if let Ok(output) = Command::new("dpkg-query")
        .args(["-W", "-f=${Package} ${Version}\n"])
        .output()
        .await
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            return text
                .lines()
                .filter_map(|line| {
                    let parts: Vec<&str> = line.splitn(2, ' ').collect();
                    if parts.len() == 2 {
                        Some(InstalledPackage {
                            name: parts[0].to_string(),
                            version: parts[1].to_string(),
                        })
                    } else {
                        None
                    }
                })
                .collect();
        }
    }

    vec![]
}

fn filter_critical_packages(packages: &[InstalledPackage]) -> Vec<InstalledPackage> {
    let critical_names: std::collections::HashSet<&str> = [
        "linux",
        "linux-lts",
        "linux-zen",
        "linux-hardened",
        "openssl",
        "libssl3",
        "openssl-libs",
        "openssh",
        "ssh",
        "curl",
        "libcurl",
        "sudo",
        "glibc",
        "libc6",
        "libc-bin",
        "systemd",
        "libsystemd",
        "bash",
        "polkit",
        "dbus",
        "python",
        "python3",
        "gnutls",
        "nss",
        "libxml2",
        "sqlite",
        "libsqlite3",
        "zlib",
        "xz",
        "liblzma",
        "gpg",
        "gnupg",
        "gpgme",
        "ca-certificates",
        "webkit2gtk",
        "webkitgtk-6.0",
        "firefox",
        "chromium",
        "thunderbird",
        "NetworkManager",
        "networkmanager",
        "bluez",
        "cups",
        "samba",
        "git",
        "docker",
        "containerd",
        "runc",
        "qemu",
        "grub",
        "kernel",
        "linux-firmware",
        "binutils",
        "gcc",
        "util-linux",
        "shadow",
        "pam",
        "libarchive",
        "rsync",
        "wget",
        "nginx",
        "apache",
        "httpd",
        "mariadb",
        "mysql",
        "postgresql",
        "redis",
        "nodejs",
        "npm",
        "php",
        "ruby",
        "go",
        "java",
        "jdk",
        "jre",
        "libpng",
        "libjpeg",
        "libtiff",
        "libwebp",
        "ffmpeg",
        "gstreamer",
        "avahi",
        "iproute2",
        "iptables",
        "nftables",
    ]
    .into_iter()
    .collect();

    packages
        .iter()
        .filter(|p| {
            let lower = p.name.to_lowercase();
            critical_names.contains(lower.as_str())
                || lower.starts_with("linux-")
                || lower.starts_with("lib") && critical_names.iter().any(|c| lower.contains(c))
        })
        .cloned()
        .collect()
}

async fn query_osv_batch(client: &Client, packages: &[InstalledPackage]) -> Vec<CveResult> {
    if packages.is_empty() {
        return vec![];
    }

    let mut results = vec![];

    // Process in batches of 100
    for chunk in packages.chunks(100) {
        let queries: Vec<serde_json::Value> = chunk
            .iter()
            .map(|p| {
                // Strip Arch-specific version suffixes (e.g., "6.8.1-arch1-1" → "6.8.1")
                let clean_version = clean_version(&p.version);
                serde_json::json!({
                    "package": {
                        "name": &p.name,
                    },
                    "version": clean_version,
                })
            })
            .collect();

        let body = serde_json::json!({ "queries": queries });

        let resp = match client
            .post(OSV_BATCH_URL)
            .json(&body)
            .timeout(std::time::Duration::from_secs(30))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                warn!("OSV batch query failed: {}", e);
                continue;
            }
        };

        let batch: OsvBatchResponse = match resp.json().await {
            Ok(b) => b,
            Err(e) => {
                warn!("OSV response parse failed: {}", e);
                continue;
            }
        };

        for (i, result) in batch.results.iter().enumerate() {
            if let Some(vulns) = &result.vulns {
                if !vulns.is_empty() && i < chunk.len() {
                    let pkg = &chunk[i];
                    let entries: Vec<VulnEntry> = vulns.iter().map(|v| osv_to_entry(v)).collect();

                    results.push(CveResult {
                        package: pkg.name.clone(),
                        installed_version: pkg.version.clone(),
                        vulnerabilities: entries,
                    });
                }
            }
        }
    }

    results
}

async fn run_arch_audit() -> Vec<ArchAuditEntry> {
    let output = Command::new("arch-audit")
        .arg("-u") // only show upgradable
        .output()
        .await;

    match output {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout);
            parse_arch_audit(&text)
        }
        _ => vec![],
    }
}

#[derive(Debug)]
struct ArchAuditEntry {
    package: String,
    cve_ids: Vec<String>,
    severity: String,
    fixed_version: Option<String>,
}

fn parse_arch_audit(output: &str) -> Vec<ArchAuditEntry> {
    let mut entries = vec![];

    for line in output.lines() {
        // arch-audit output format:
        // "package is affected by CVE-XXXX-XXXX, CVE-XXXX-XXXX. (High)"
        // "package is affected by CVE-XXXX-XXXX. Update to X.Y.Z! (Critical)"
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.splitn(2, " is affected by ").collect();
        if parts.len() != 2 {
            continue;
        }

        let package = parts[0].trim().to_string();
        let rest = parts[1];

        // Extract CVE IDs
        let cve_ids: Vec<String> = rest
            .split(|c: char| c == ',' || c == '.')
            .filter_map(|s| {
                let s = s.trim();
                if s.starts_with("CVE-") || s.starts_with("cve-") {
                    Some(s.to_uppercase())
                } else {
                    None
                }
            })
            .collect();

        // Extract severity
        let severity = if rest.contains("(Critical)") || rest.contains("(critical)") {
            "CRITICAL"
        } else if rest.contains("(High)") || rest.contains("(high)") {
            "HIGH"
        } else if rest.contains("(Medium)") || rest.contains("(medium)") {
            "MEDIUM"
        } else if rest.contains("(Low)") || rest.contains("(low)") {
            "LOW"
        } else {
            "UNKNOWN"
        };

        // Extract fixed version
        let fixed = if let Some(pos) = rest.find("Update to ") {
            let after = &rest[pos + 10..];
            after
                .split(|c: char| c == '!' || c == '.' || c == ' ')
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        };

        if !cve_ids.is_empty() {
            entries.push(ArchAuditEntry {
                package,
                cve_ids,
                severity: severity.to_string(),
                fixed_version: fixed,
            });
        }
    }

    entries
}

async fn lookup_cve_details(client: &Client, entries: &[ArchAuditEntry]) -> Vec<CveResult> {
    let mut results = vec![];

    for entry in entries {
        let mut vulns = vec![];

        for cve_id in &entry.cve_ids {
            // Try to look up details from OSV
            let url = format!("{}/{}", OSV_VULN_URL, cve_id);
            match client
                .get(&url)
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(vuln) = resp.json::<OsvVuln>().await {
                        vulns.push(osv_to_entry(&vuln));
                    } else {
                        vulns.push(VulnEntry {
                            id: cve_id.clone(),
                            aliases: vec![],
                            summary: format!("{} 存在已知漏洞（來自 arch-audit）", entry.package),
                            severity: entry.severity.clone(),
                            cvss_score: None,
                            fixed_version: entry.fixed_version.clone(),
                            published: None,
                            reference_urls: vec![
                                format!("https://security.archlinux.org/{}", cve_id),
                                format!("https://nvd.nist.gov/vuln/detail/{}", cve_id),
                            ],
                        });
                    }
                }
                _ => {
                    vulns.push(VulnEntry {
                        id: cve_id.clone(),
                        aliases: vec![],
                        summary: format!("{} 存在已知漏洞（來自 arch-audit）", entry.package),
                        severity: entry.severity.clone(),
                        cvss_score: None,
                        fixed_version: entry.fixed_version.clone(),
                        published: None,
                        reference_urls: vec![format!(
                            "https://nvd.nist.gov/vuln/detail/{}",
                            cve_id
                        )],
                    });
                }
            }
        }

        results.push(CveResult {
            package: entry.package.clone(),
            installed_version: String::new(),
            vulnerabilities: vulns,
        });
    }

    results
}

fn osv_to_entry(v: &OsvVuln) -> VulnEntry {
    let id = v.id.clone().unwrap_or_default();

    let aliases = v.aliases.clone().unwrap_or_default();

    let summary = v
        .summary
        .clone()
        .or_else(|| {
            v.details.as_ref().map(|d| {
                if d.len() > 200 {
                    format!("{}...", &d[..200])
                } else {
                    d.clone()
                }
            })
        })
        .unwrap_or_else(|| format!("Vulnerability {}", id));

    // Extract CVSS score
    let (severity, cvss_score) = extract_severity(v);

    // Extract fixed version
    let fixed_version = v
        .affected
        .as_ref()
        .and_then(|affs| affs.first())
        .and_then(|a| a.ranges.as_ref())
        .and_then(|ranges| ranges.first())
        .and_then(|r| r.events.as_ref())
        .and_then(|events| events.iter().filter_map(|e| e.fixed.clone()).last());

    let published = v.published.clone();

    let reference_urls: Vec<String> = v
        .references
        .as_ref()
        .map(|refs| {
            refs.iter()
                .filter_map(|r| r.url.clone())
                .filter(|u| {
                    u.contains("nvd.nist.gov")
                        || u.contains("cve.org")
                        || u.contains("github.com/advisories")
                })
                .take(3)
                .collect()
        })
        .unwrap_or_default();

    VulnEntry {
        id,
        aliases,
        summary,
        severity,
        cvss_score,
        fixed_version,
        published,
        reference_urls,
    }
}

fn extract_severity(v: &OsvVuln) -> (String, Option<f64>) {
    if let Some(sevs) = &v.severity {
        for sev in sevs {
            if let Some(score_str) = &sev.score {
                // CVSS vector string: "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"
                // or just a score: "9.8"
                if let Ok(score) = score_str.parse::<f64>() {
                    let level = cvss_to_severity(score);
                    return (level, Some(score));
                }
                // Try to extract score from CVSS vector
                if score_str.contains("CVSS:") {
                    if let Some(base_score) = parse_cvss_score(score_str) {
                        let level = cvss_to_severity(base_score);
                        return (level, Some(base_score));
                    }
                }
            }
        }
    }
    ("UNKNOWN".into(), None)
}

fn cvss_to_severity(score: f64) -> String {
    if score >= 9.0 {
        "CRITICAL".into()
    } else if score >= 7.0 {
        "HIGH".into()
    } else if score >= 4.0 {
        "MEDIUM".into()
    } else if score > 0.0 {
        "LOW".into()
    } else {
        "UNKNOWN".into()
    }
}

fn parse_cvss_score(vector: &str) -> Option<f64> {
    // Very simplified CVSS score estimation from vector
    // Real implementation would calculate the full score
    let parts: Vec<&str> = vector.split('/').collect();
    let mut score: f64 = 5.0;

    for part in &parts {
        match *part {
            "AV:N" => score += 1.5,
            "AV:A" => score += 0.5,
            "AC:L" => score += 1.0,
            "PR:N" => score += 1.0,
            "UI:N" => score += 0.5,
            "C:H" => score += 0.5,
            "I:H" => score += 0.5,
            "A:H" => score += 0.5,
            "C:N" => score -= 0.5,
            "I:N" => score -= 0.5,
            "A:N" => score -= 0.5,
            _ => {}
        }
    }

    Some(score.clamp(0.0, 10.0))
}

fn clean_version(version: &str) -> String {
    // Strip distro-specific suffixes
    // "6.8.1-arch1-1" → "6.8.1"
    // "3.0.13-1" → "3.0.13"
    let v = version.split('-').next().unwrap_or(version);
    // Strip epoch "1:2.3.4" → "2.3.4"
    let v = if let Some(pos) = v.find(':') {
        &v[pos + 1..]
    } else {
        v
    };
    v.to_string()
}
