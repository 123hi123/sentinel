pub mod store;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub severity: String,
    pub confidence: String,
    pub category: String,
    pub title: String,
    pub description: String,
    pub evidence: Evidence,
    pub references: Vec<String>,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    #[serde(rename = "sourceCommand")]
    pub source_command: String,
    pub observed: String,
    pub expected: String,
    pub location: Option<String>,
}
