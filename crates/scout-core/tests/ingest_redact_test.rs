//! Tests for secret redaction.

use scout_core::ingest::{redact, clean_and_redact, TranscriptMessage, SECRET_PATTERNS};

#[test]
fn test_redact_openai_key() {
    let input = "My key is sk-abcdefghijklmnopqrstuvwxyz0123456789";
    let output = redact(input);
    assert!(!output.contains("sk-"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_github_token() {
    let input = "Token: ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghij";
    let output = redact(input);
    assert!(!output.contains("ghp_"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_slack_token() {
    let input = "Slack: xoxb-123456789-abcdefgh";
    let output = redact(input);
    assert!(!output.contains("xoxb-"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_bearer_token() {
    let input = "Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.abc123";
    let output = redact(input);
    assert!(!output.contains("Bearer ey"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_aws_key() {
    let input = "AWS key: AKIAIOSFODNN7EXAMPLE";
    let output = redact(input);
    assert!(!output.contains("AKIA"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_pem_key() {
    let input = "Key: -----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQEA...";
    let output = redact(input);
    assert!(!output.contains("PRIVATE KEY"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_jwt_token() {
    let input = "Token: eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N";
    let output = redact(input);
    assert!(!output.contains("eyJ"));
    assert!(output.contains("[REDACTED]"));
}

#[test]
fn test_redact_multiple_secrets() {
    let input = "Key: sk-abcdefghijklmnopqrstuvwxyz0123456789 and also ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghij";
    let output = redact(input);
    assert!(!output.contains("sk-"));
    assert!(!output.contains("ghp_"));
    // Both should be redacted
    let count = output.matches("[REDACTED]").count();
    assert!(count >= 2, "Expected at least 2 redactions, got {}", count);
}

#[test]
fn test_redact_no_secrets() {
    let input = "Hello world, this is a normal message with no secrets.";
    let output = redact(input);
    assert_eq!(output, input);
}

#[test]
fn test_clean_and_redact_strips_system_bootstrap() {
    let messages = vec![
        TranscriptMessage::new("system", "You are a helpful AI assistant."),
        TranscriptMessage::new("user", "Hello"),
        TranscriptMessage::new("assistant", "Hi there!"),
    ];
    let cleaned = clean_and_redact(messages);
    // System bootstrap message should be removed
    assert!(!cleaned.iter().any(|m| m.role == "system"));
    assert_eq!(cleaned.len(), 2);
}

#[test]
fn test_clean_and_redact_strips_empty() {
    let messages = vec![
        TranscriptMessage::new("user", "Hello"),
        TranscriptMessage::new("assistant", ""),
        TranscriptMessage::new("user", "World"),
    ];
    let cleaned = clean_and_redact(messages);
    assert_eq!(cleaned.len(), 2); // Empty assistant message removed
}

#[test]
fn test_clean_and_redact_strips_timestamp_prefixes() {
    let messages = vec![
        TranscriptMessage::new("user", "[2024-01-15 10:30:00] Hello there"),
    ];
    let cleaned = clean_and_redact(messages);
    assert_eq!(cleaned[0].content, "Hello there");
}

#[test]
fn test_all_patterns_compile() {
    for pattern in SECRET_PATTERNS {
        regex::Regex::new(pattern).expect(&format!("Pattern failed to compile: {}", pattern));
    }
}

#[test]
fn test_no_seeds_leaked() {
    // Comprehensive test: feed known secrets, verify none appear in output
    let secrets = vec![
        "sk-abcdefghijklmnopqrstuvwxyz0123456789",
        "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghij",
        "gho_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghij",
        "xoxb-123456789-abcdefgh",
        "xoxp-123456789-abcdefgh",
        "xoxs-123456789-abcdefgh",
        "AKIAIOSFODNN7EXAMPLE",
        "-----BEGIN RSA PRIVATE KEY-----",
    ];

    let input = secrets.join("\n");
    let output = redact(&input);

    for secret in &secrets {
        assert!(
            !output.contains(secret),
            "Secret leaked: {} in output: {}",
            secret,
            output
        );
    }
}
