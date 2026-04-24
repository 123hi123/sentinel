use super::Finding;
use std::path::PathBuf;

pub struct FindingStore {
    path: PathBuf,
}

impl FindingStore {
    pub fn new() -> Self {
        let dir = std::env::current_dir().unwrap_or_default().join("data");
        std::fs::create_dir_all(&dir).ok();
        Self {
            path: dir.join("findings.jsonl"),
        }
    }

    pub fn append(&self, findings: &[Finding]) -> anyhow::Result<()> {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        for f in findings {
            let line = serde_json::to_string(f)?;
            writeln!(file, "{}", line)?;
        }
        Ok(())
    }

    pub fn read_all(&self) -> Vec<Finding> {
        if !self.path.exists() {
            return vec![];
        }
        let data = std::fs::read_to_string(&self.path).unwrap_or_default();
        data.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    pub fn clear(&self) {
        std::fs::write(&self.path, "").ok();
    }
}
