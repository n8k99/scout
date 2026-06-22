//! Tests for transcript parsers.

use scout_core::ingest::{
    parse_jsonl, parse_json_array, parse_transcript, detect_format, IngestFormat,
};

#[test]
fn test_parse_jsonl_single_message() {
    let input = r#"{"role": "user", "content": "Hello"}"#;
    let transcript = parse_jsonl(input).unwrap();
    assert_eq!(transcript.messages.len(), 1);
    assert_eq!(transcript.messages[0].role, "user");
    assert_eq!(transcript.messages[0].content, "Hello");
}

#[test]
fn test_parse_jsonl_multiple_messages() {
    let input = r#"{"role": "user", "content": "Hi"}
{"role": "assistant", "content": "Hello!"}
{"role": "user", "content": "Bye"}"#;
    let transcript = parse_jsonl(input).unwrap();
    assert_eq!(transcript.messages.len(), 3);
    assert_eq!(transcript.messages[0].role, "user");
    assert_eq!(transcript.messages[1].role, "assistant");
    assert_eq!(transcript.messages[2].role, "user");
}

#[test]
fn test_parse_jsonl_skips_empty_lines() {
    let input = r#"{"role": "user", "content": "Hi"}

{"role": "assistant", "content": "Hello!"}
"#;
    let transcript = parse_jsonl(input).unwrap();
    assert_eq!(transcript.messages.len(), 2);
}

#[test]
fn test_parse_jsonl_skips_malformed_lines() {
    let input = r#"{"role": "user", "content": "Hi"}
this is not json
{"role": "assistant", "content": "Hello!"}"#;
    let transcript = parse_jsonl(input).unwrap();
    assert_eq!(transcript.messages.len(), 2);
}

#[test]
fn test_parse_json_array() {
    let input = r#"[
        {"role": "user", "content": "Hi"},
        {"role": "assistant", "content": "Hello!"}
    ]"#;
    let transcript = parse_json_array(input).unwrap();
    assert_eq!(transcript.messages.len(), 2);
}

#[test]
fn test_parse_json_array_empty() {
    let transcript = parse_json_array("[]").unwrap();
    assert!(transcript.messages.is_empty());
}

#[test]
fn test_parse_auto_detect_jsonl() {
    let input = r#"{"role": "user", "content": "Hi"}"#;
    assert_eq!(detect_format(input), IngestFormat::Jsonl);
    let transcript = parse_transcript(input, None).unwrap();
    assert_eq!(transcript.messages.len(), 1);
}

#[test]
fn test_parse_auto_detect_json_array() {
    let input = r#"[{"role": "user", "content": "Hi"}]"#;
    assert_eq!(detect_format(input), IngestFormat::JsonArray);
    let transcript = parse_transcript(input, None).unwrap();
    assert_eq!(transcript.messages.len(), 1);
}

#[test]
fn test_parse_alternate_field_names() {
    // Test "name" instead of "role", "text" instead of "content"
    let input = r#"{"name": "user", "text": "Hello"}"#;
    let transcript = parse_jsonl(input).unwrap();
    assert_eq!(transcript.messages.len(), 1);
    assert_eq!(transcript.messages[0].role, "user");
    assert_eq!(transcript.messages[0].content, "Hello");
}

#[test]
fn test_parse_timestamp_field() {
    let input = r#"{"role": "user", "content": "Hi", "timestamp": "2026-06-15T10:00:00Z"}"#;
    let transcript = parse_jsonl(input).unwrap();
    assert_eq!(transcript.messages[0].timestamp, Some("2026-06-15T10:00:00Z".to_string()));
}
