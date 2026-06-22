//! Markdown emitter — convert cleaned transcripts into dated, wikilinked notes.

use crate::crawl::extract_links;
use crate::ingest::types::Transcript;
use anyhow::Result;
use chrono::Local;
use sha2::{Digest, Sha256};
use slug::slugify;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Emit a dated markdown record from a transcript.
///
/// Returns the path of the created/updated file.
/// Idempotent: re-running with the same input overwrites the existing record.
pub fn emit_record(transcript: &Transcript, root: &Path, input_hash: &str) -> Result<PathBuf> {
    let dir = root.join("Scout").join("Ingested");
    fs::create_dir_all(&dir)?;

    let date_str = transcript.date_string();
    let title = derive_title(&transcript.messages);
    let slug = derive_slug(&title);
    let filename = format!("{} - {}.md", date_str, slug);

    // Check for existing record with same content hash (idempotency)
    if let Some(existing) = find_existing_record(&dir, input_hash)? {
        // Update existing record
        let content = build_record_content(transcript, &title, input_hash);
        fs::write(&existing, content)?;
        return Ok(existing);
    }

    // Create new record (handle filename collision)
    let filepath = unique_path(&dir.join(&filename))?;
    let content = build_record_content(transcript, &title, input_hash);
    fs::write(&filepath, content)?;
    Ok(filepath)
}

/// Derive a title from the first user message.
pub fn derive_title(messages: &[crate::ingest::TranscriptMessage]) -> String {
    for msg in messages {
        let role = msg.role.to_lowercase();
        if role == "user" || role == "human" {
            let content = msg.content.trim();
            if !content.is_empty() {
                // Take first ~60 characters as title
                let truncated = if content.len() > 60 {
                    format!("{}...", &content[..57])
                } else {
                    content.to_string()
                };
                return truncated;
            }
        }
    }

    // Fallback: use date
    format!("Conversation {}", Local::now().format("%Y-%m-%d"))
}

/// Derive a URL-safe slug from a title.
pub fn derive_slug(title: &str) -> String {
    let mut s = slugify(title);
    if s.is_empty() {
        s = "conversation".to_string();
    }
    // Limit slug length
    if s.len() > 80 {
        s = s[..80].to_string();
    }
    s
}

/// Build the full markdown content for a record.
fn build_record_content(transcript: &Transcript, title: &str, input_hash: &str) -> String {
    let date = Local::now().to_rfc3339();
    let source = transcript.source.as_deref().unwrap_or("unknown");

    // Collect wikilinks from conversation content
    let wikilinks = extract_wikilinks_from_transcript(transcript);

    let wikilinks_str = wikilinks
        .iter()
        .map(|link| format!("[[{}]]", link))
        .collect::<Vec<_>>()
        .join(" ");

    let mut body = format!(
        r#"---
date: {}
type: "[[Ingested]]"
source: "{}"
title: "{}"
input_hash: {}
---

# {}

Tags: {}

---

"#,
        date, source, title, input_hash, title, wikilinks_str,
    );

    // Write messages with speaker labels
    for msg in &transcript.messages {
        let role_label = format_role(&msg.role);
        body.push_str(&format!("**{}:**\n\n{}\n\n---\n\n", role_label, msg.content));
    }

    body
}

/// Format a role into a speaker label.
fn format_role(role: &str) -> String {
    match role.to_lowercase().as_str() {
        "user" | "human" => "User".to_string(),
        "assistant" | "ai" | "bot" | "model" => "Assistant".to_string(),
        "system" => "System".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                None => "Unknown".to_string(),
                Some(c) => c.to_uppercase().to_string() + chars.as_str(),
            }
        }
    }
}

/// Extract wikilinks from all message content in a transcript.
fn extract_wikilinks_from_transcript(transcript: &Transcript) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut links = Vec::new();

    for msg in &transcript.messages {
        let found = extract_links(&msg.content);
        for link in found {
            if seen.insert(link.clone()) {
                // Capitalize for wikilink style
                let capitalized = capitalize_first(&link);
                links.push(capitalized);
            }
        }
    }

    links.sort();
    links.dedup();
    links
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
    }
}

/// Find an existing record with the same input hash.
fn find_existing_record(dir: &Path, input_hash: &str) -> Result<Option<PathBuf>> {
    if !dir.exists() {
        return Ok(None);
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.extension().map(|e| e == "md").unwrap_or(false) {
            continue;
        }

        let content = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if content.contains(&format!("input_hash: {}", input_hash)) {
            return Ok(Some(path));
        }
    }

    Ok(None)
}

/// Create a unique path if the file already exists.
fn unique_path(base: &Path) -> Result<PathBuf> {
    if !base.exists() {
        return Ok(base.to_path_buf());
    }

    let stem = base.file_stem().unwrap().to_string_lossy();
    let ext = base.extension().unwrap().to_string_lossy();
    let parent = base.parent().unwrap();

    for i in 2..100 {
        let candidate = parent.join(format!("{} ({i}).{}", stem, ext));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }

    anyhow::bail!("Too many duplicate files for {}", base.display());
}

/// Compute a hash of the input file content for idempotency tracking.
pub fn hash_input(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    let result = hasher.finalize();
    format!("{:x}", result)
}

/// Full ingest pipeline: parse → clean → redact → emit.
pub fn ingest_file(
    input_content: &str,
    root: &Path,
) -> Result<PathBuf> {
    // Detect format and parse
    let transcript = crate::ingest::parsers::parse_transcript(input_content, None)?;

    // Hash input for idempotency
    let input_hash = hash_input(input_content);

    // Clean and redact
    let messages = crate::ingest::redact::clean_and_redact(transcript.messages);

    // Build cleaned transcript
    let cleaned = Transcript {
        messages,
        source_title: transcript.source_title,
        source: transcript.source,
    };

    // Emit record
    emit_record(&cleaned, root, &input_hash)
}
