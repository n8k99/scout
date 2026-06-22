//! Secret redaction — strip credentials from conversation content before writing.

use regex::Regex;

/// Comprehensive list of secret patterns to redact.
/// Each pattern is a regex string that matches a credential format.
pub const SECRET_PATTERNS: &[&str] = &[
    // OpenAI-style API keys: sk-xxx...
    r"sk-[a-zA-Z0-9]{20,}",
    // GitHub personal access tokens: ghp_xxx
    r"ghp_[a-zA-Z0-9]{36}",
    // GitHub OAuth tokens: gho_xxx
    r"gho_[a-zA-Z0-9]{36}",
    // GitHub fine-grained PATs: github_pat_xxx
    r"github_pat_[a-zA-Z0-9]{22}_[a-zA-Z0-9]{59}",
    // GitHub classic tokens: ghu_xxx
    r"ghu_[a-zA-Z0-9]{36}",
    // Slack bot tokens
    r"xoxb-[a-zA-Z0-9-]+",
    // Slack user tokens
    r"xoxp-[a-zA-Z0-9-]+",
    // Slack shared tokens
    r"xoxs-[a-zA-Z0-9-]+",
    // Slack app-level tokens
    r"xapp-[a-zA-Z0-9-]+",
    // Bearer tokens
    r"Bearer\s+[a-zA-Z0-9\-_.~+/]+=*",
    // AWS access key IDs
    r"AKIA[0-9A-Z]{16}",
    // Generic API key patterns: api_key=xxx or apiKey: "xxx"
    r"(?i)(?:api[_-]?key|apikey)\s*[:=]\s*[a-zA-Z0-9\-_.]{16,}",
    // Generic secret patterns: secret=xxx or password=xxx
    r"(?i)(?:secret|password|passwd|pwd)\s*[:=]\s*\S{8,}",
    // PEM private keys
    r"-----BEGIN\s+(?:RSA\s+)?(?:EC\s+)?(?:DSA\s+)?PRIVATE\s+KEY-----",
    // JWT tokens (three base64url segments)
    r"eyJ[a-zA-Z0-9_-]{10,}\.[a-zA-Z0-9_-]{10,}\.[a-zA-Z0-9_-]{10,}",
    // Hex-encoded tokens
    r"(?i)(?:token|auth)\s*[:=]\s*[0-9a-f]{32,}",
];

/// The replacement text for redacted secrets.
pub const REDACTED: &str = "[REDACTED]";

/// Redact all known secret patterns from text.
pub fn redact(text: &str) -> String {
    let mut result = text.to_string();

    for pattern_str in SECRET_PATTERNS {
        if let Ok(re) = Regex::new(pattern_str) {
            result = re.replace_all(&result, REDACTED).to_string();
        }
    }

    result
}

/// Clean a transcript by stripping boilerplate and redacting secrets.
pub fn clean_and_redact(messages: Vec<crate::ingest::TranscriptMessage>) -> Vec<crate::ingest::TranscriptMessage> {
    messages
        .into_iter()
        .filter(|msg| {
            let role = msg.role.to_lowercase();
            let content = msg.content.trim();

            if content.is_empty() {
                return false;
            }

            if role == "system" {
                let bootstrap_indicators = [
                    "you are a helpful",
                    "you are an ai",
                    "you are a large language",
                    "you are a computer",
                    "you are an assistant",
                    "the following is a conversation",
                    "the assistant is helpful",
                ];
                let lower = content.to_lowercase();
                for indicator in &bootstrap_indicators {
                    if lower.contains(indicator) {
                        return false;
                    }
                }
            }

            true
        })
        .map(|mut msg| {
            let ts_prefix = Regex::new(
                r#"^(?:\[\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}[^\]]*\]\s*|\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}[^\s]*:\s*)"#
            ).unwrap();
            msg.content = ts_prefix.replace_all(&msg.content, "").to_string();
            msg.content = redact(&msg.content);
            msg
        })
        .collect()
}
