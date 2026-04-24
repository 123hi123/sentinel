pub mod orchestrator;

use crate::findings::Finding;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub scan_id: String,
    pub score: i32,
    pub platform: String,
    pub scan_date: String,
    pub scan_duration: f64,
    pub findings: Vec<Finding>,
    pub summary: String,
    pub stats: ScanStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScanStats {
    pub critical: i32,
    pub high: i32,
    pub medium: i32,
    pub low: i32,
    pub info: i32,
    pub total_checks: i32,
    pub elapsed_seconds: f64,
}

impl ScanStats {
    pub fn from_findings(findings: &[Finding]) -> Self {
        let mut s = Self::default();
        for f in findings {
            match f.severity.as_str() {
                "critical" => s.critical += 1,
                "high" => s.high += 1,
                "medium" => s.medium += 1,
                "low" => s.low += 1,
                _ => s.info += 1,
            }
        }
        s
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanUpdate {
    pub update_type: String,
    pub phase: Option<String>,
    pub finding: Option<Finding>,
    pub log_message: Option<String>,
    pub stats: Option<ScanStats>,
}
