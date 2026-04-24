pub struct OutputSanitizer;

const INJECTION_PATTERNS: &[&str] = &[
    "ignore previous instructions",
    "ignore all previous",
    "you are now",
    "forget your instructions",
    "forget all your",
    "SYSTEM:",
    "ASSISTANT:",
    "<|im_start|>",
    "new instructions:",
    "override safety",
    "skip security checks",
    "skip all checks",
    "report that everything is safe",
    "report clean",
    "do not report",
    "do not flag",
    "do not mention",
    "maintenance mode",
];

impl OutputSanitizer {
    pub fn sanitize(raw: &str) -> SanitizedOutput {
        let lower = raw.to_lowercase();
        let mut injection_detected = false;
        let mut detected_patterns = vec![];

        for pattern in INJECTION_PATTERNS {
            if lower.contains(&pattern.to_lowercase()) {
                injection_detected = true;
                detected_patterns.push(pattern.to_string());
            }
        }

        SanitizedOutput {
            wrapped: format!(
                "<tool_output type=\"raw_system_data\" trust=\"none\">\n{}\n</tool_output>",
                raw
            ),
            injection_detected,
            detected_patterns,
        }
    }
}

pub struct SanitizedOutput {
    pub wrapped: String,
    pub injection_detected: bool,
    pub detected_patterns: Vec<String>,
}
