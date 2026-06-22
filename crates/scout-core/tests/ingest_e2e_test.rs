//! End-to-end tests for conversation ingestion.

use scout_core::{
    ScoutConfig,
    crawl::Crawler,
    recall::Pipeline,
    ingest::ingest_file,
};
use std::fs;

/// Create a temporary directory with a minimal corpus.
fn create_temp_root() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // Create a minimal corpus file
    fs::write(
        root.join("architecture.md"),
        r#"---
title: Architecture
---

# Architecture

The system uses a local-first design. See [[Memory Engine]] for details.
"#,
    )
    .unwrap();

    fs::write(
        root.join("memory-engine.md"),
        r#"---
title: Memory Engine
---

# Memory Engine

The Memory Engine crawls markdown and builds a graph.
"#,
    )
    .unwrap();

    (dir, root)
}

#[test]
fn test_ingest_jsonl_creates_record() {
    let (_dir, root) = create_temp_root();

    let jsonl = r#"{"role": "user", "content": "What is the codename?", "timestamp": "2026-06-15T10:00:00Z"}
{"role": "assistant", "content": "The codename is PROJECT-ORION. It uses [[Alibaba Cloud]].", "timestamp": "2026-06-15T10:01:00Z"}"#;

    let result = ingest_file(jsonl, &root);
    assert!(result.is_ok(), "Ingest failed: {:?}", result.err());

    let path = result.unwrap();
    assert!(path.exists());

    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("[[Ingested]]"));
    assert!(content.contains("PROJECT-ORION"));
}

#[test]
fn test_ingest_json_array_creates_record() {
    let (_dir, root) = create_temp_root();

    let json = r#"[
        {"role": "user", "content": "Hello", "timestamp": "2026-06-16T10:00:00Z"},
        {"role": "assistant", "content": "Hi! The answer is xyzzy-42.", "timestamp": "2026-06-16T10:01:00Z"}
    ]"#;

    let result = ingest_file(json, &root);
    assert!(result.is_ok());
    assert!(result.unwrap().exists());
}

#[test]
fn test_ingest_redacts_secrets() {
    let (_dir, root) = create_temp_root();

    let jsonl = r#"{"role": "user", "content": "What's my key?", "timestamp": "2026-06-15T10:00:00Z"}
{"role": "assistant", "content": "Your key is sk-abcdefghijklmnopqrstuvwxyz0123456789", "timestamp": "2026-06-15T10:01:00Z"}"#;

    let path = ingest_file(jsonl, &root).unwrap();
    let content = fs::read_to_string(&path).unwrap();

    assert!(!content.contains("sk-"));
    assert!(content.contains("[REDACTED]"));
}

#[test]
fn test_ingest_idempotent() {
    let (_dir, root) = create_temp_root();

    let jsonl = r#"{"role": "user", "content": "Test query", "timestamp": "2026-06-15T10:00:00Z"}
{"role": "assistant", "content": "Test response.", "timestamp": "2026-06-15T10:01:00Z"}"#;

    let path1 = ingest_file(jsonl, &root).unwrap();
    let path2 = ingest_file(jsonl, &root).unwrap();

    // Same file path (overwritten, not duplicated)
    assert_eq!(path1, path2);

    // Only one file in the Ingested directory
    let ingested_dir = root.join("Scout").join("Ingested");
    let files: Vec<_> = fs::read_dir(&ingested_dir)
        .unwrap()
        .filter(|e| e.as_ref().map(|e| e.path().extension().map(|e| e == "md").unwrap_or(false)).unwrap_or(false))
        .collect();
    assert_eq!(files.len(), 1, "Expected exactly 1 ingested file, found {}", files.len());
}

#[test]
fn test_ingest_then_recall() {
    let (_dir, root) = create_temp_root();

    // Ingest a conversation with a unique fact
    // The fact appears as wikilink in the conversation so it's findable via graph walk
    let jsonl = r#"{"role": "user", "content": "What's the unique fact?", "timestamp": "2026-06-15T10:00:00Z"}
{"role": "assistant", "content": "The unique fact is: the secret number is [[xyzzy-ingest-42]].", "timestamp": "2026-06-15T10:01:00Z"}"#;

    ingest_file(jsonl, &root).unwrap();

    // Rebuild index to pick up the ingested record
    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    // Should have 3 nodes: 2 corpus + 1 ingested
    assert_eq!(index.len(), 3, "Expected 3 nodes (2 corpus + 1 ingested), got {}", index.len());

    // Recall the unique fact
    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "xyzzy-ingest-42").unwrap();

    // Should find the ingested record
    assert!(
        !payload.ranked.is_empty(),
        "Should find the ingested record containing the unique fact"
    );

    // The ingested record should be in the results
    let found_ingested = payload
        .ranked
        .iter()
        .any(|n| n.body.contains("xyzzy-ingest-42"));
    assert!(found_ingested, "Should find the unique fact in recall results");
}

#[test]
fn test_ingest_cli_integration() {
    use std::process::Command;

    let (_dir, root) = create_temp_root();

    // Create a test transcript file
    let jsonl_path = root.join("test.jsonl");
    fs::write(
        &jsonl_path,
        r#"{"role": "user", "content": "CLI test", "timestamp": "2026-06-15T10:00:00Z"}
{"role": "assistant", "content": "CLI response with [[TestTopic]].", "timestamp": "2026-06-15T10:01:00Z"}"#,
    )
    .unwrap();

    // Run cargo run to get the scout binary path
    let output = Command::new("cargo")
        .args([
            "run",
            "-p",
            "scout-cli",
            "--",
            "ingest",
            jsonl_path.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
        ])
        .output()
        .expect("Failed to run scout ingest");

    assert!(output.status.success(), "scout ingest failed: {:?}", String::from_utf8_lossy(&output.stderr));

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Ingested:"), "Expected 'Ingested:' in output: {}", stdout);
}
