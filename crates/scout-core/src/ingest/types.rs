//! Types for parsed conversation transcripts.

use serde::Deserialize;

/// A single message in a conversation transcript.
#[derive(Debug, Clone, Deserialize)]
pub struct TranscriptMessage {
    pub role: String,
    pub content: String,
    pub timestamp: Option<String>,
}

impl TranscriptMessage {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            timestamp: None,
        }
    }

    pub fn with_timestamp(mut self, ts: impl Into<String>) -> Self {
        self.timestamp = Some(ts.into());
        self
    }
}

/// A fully parsed conversation transcript.
#[derive(Debug, Clone)]
pub struct Transcript {
    pub messages: Vec<TranscriptMessage>,
    /// Optional title derived from the conversation.
    pub source_title: Option<String>,
    /// The source file path or identifier.
    pub source: Option<String>,
}

impl Transcript {
    pub fn new(messages: Vec<TranscriptMessage>) -> Self {
        Self {
            messages,
            source_title: None,
            source: None,
        }
    }

    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Get the date string from the first message with a timestamp, or today.
    pub fn date_string(&self) -> String {
        for msg in &self.messages {
            if let Some(ts) = &msg.timestamp {
                // Try to parse ISO timestamp
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
                    return dt.format("%Y-%m-%d").to_string();
                }
                // Try common formats
                for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%d"] {
                    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(ts, fmt) {
                        return dt.format("%Y-%m-%d").to_string();
                    }
                }
            }
        }
        chrono::Local::now().format("%Y-%m-%d").to_string()
    }
}

/// Supported input formats for transcript parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestFormat {
    /// Line-delimited JSON: one JSON object per line.
    Jsonl,
    /// JSON array: `[{...}, {...}]`.
    JsonArray,
}
