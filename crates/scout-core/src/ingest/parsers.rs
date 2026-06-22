//! Transcript parsers for JSONL and JSON array formats.

use crate::ingest::types::{IngestFormat, Transcript, TranscriptMessage};
use anyhow::{Context, Result};

/// Parse a transcript from raw input, auto-detecting the format.
pub fn parse_transcript(input: &str, format: Option<IngestFormat>) -> Result<Transcript> {
    let format = format.unwrap_or_else(|| detect_format(input));

    match format {
        IngestFormat::Jsonl => parse_jsonl(input),
        IngestFormat::JsonArray => parse_json_array(input),
    }
}

/// Detect whether input is JSONL or JSON array.
pub fn detect_format(input: &str) -> IngestFormat {
    let trimmed = input.trim();
    if trimmed.starts_with('[') {
        IngestFormat::JsonArray
    } else {
        IngestFormat::Jsonl
    }
}

/// Parse line-delimited JSON transcript.
/// Each line: `{ "role": "...", "content": "...", "timestamp": "..." }`
pub fn parse_jsonl(input: &str) -> Result<Transcript> {
    let mut messages = Vec::new();

    for (line_num, line) in input.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        // Try parsing as a generic JSON object
        if let Ok(obj) = serde_json::from_str::<serde_json::Value>(line) {
            if let Some(msg) = json_value_to_message(&obj) {
                messages.push(msg);
            }
        } else {
            // Skip non-JSON lines silently (common in export files)
            eprintln!("Warning: skipping non-JSON line {}", line_num + 1);
        }
    }

    Ok(Transcript::new(messages))
}

/// Parse JSON array transcript.
/// Format: `[{ "role": "...", "content": "...", "timestamp": "..." }]`
pub fn parse_json_array(input: &str) -> Result<Transcript> {
    let values: Vec<serde_json::Value> =
        serde_json::from_str(input).context("Failed to parse JSON array")?;

    let mut messages = Vec::new();
    for (i, obj) in values.iter().enumerate() {
        if let Some(msg) = json_value_to_message(obj) {
            messages.push(msg);
        } else {
            eprintln!("Warning: could not parse message at index {}", i);
        }
    }

    Ok(Transcript::new(messages))
}

/// Convert a JSON value to a TranscriptMessage.
/// Handles various field name conventions:
/// - role: "role", "name", "author", "sender"
/// - content: "content", "text", "message", "body"
/// - timestamp: "timestamp", "time", "created_at", "date"
fn json_value_to_message(obj: &serde_json::Value) -> Option<TranscriptMessage> {
    let role = obj.get("role")
        .or_else(|| obj.get("name"))
        .or_else(|| obj.get("author"))
        .or_else(|| obj.get("sender"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();

    let content = obj.get("content")
        .or_else(|| obj.get("text"))
        .or_else(|| obj.get("message"))
        .or_else(|| obj.get("body"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let timestamp = obj.get("timestamp")
        .or_else(|| obj.get("time"))
        .or_else(|| obj.get("created_at"))
        .or_else(|| obj.get("date"))
        .and_then(|v| v.as_str())
        .map(String::from);

    // Skip completely empty messages
    if content.is_empty() && role == "unknown" {
        return None;
    }

    let mut msg = TranscriptMessage::new(role, content);
    if let Some(ts) = timestamp {
        msg = msg.with_timestamp(ts);
    }
    Some(msg)
}
