//! Integration tests for Scout core functionality.

use scout_core::{
    ScoutConfig,
    crawl::Crawler,
    recall::Pipeline,
    persist::WriteBack,
    dispatch::{LocalDispatch, Dispatch},
};
use std::fs;
use std::path::PathBuf;

/// Create a temporary test corpus in a temp directory.
fn create_test_corpus() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    let files = vec![
        ("architecture.md", r#"---
title: Architecture
---

# Architecture

The system uses a three-tier design. The [[Memory Engine]] handles persistence.
The [[Dispatch Layer]] routes requests. [[Security]] is enforced at every boundary.

Key principle: local-first, no data leaves the device.
"#),
        ("memory-engine.md", r#"---
title: Memory Engine
---

# Memory Engine

The Memory Engine is a wikilink graph crawler. It powers the [[Architecture]].

It uses a [[Crawler]] to discover files and a [[Recall Pipeline]] to rank results.
It also uses [[Write Back]] to persist exchanges.
"#),
        ("crawler.md", r#"---
title: Crawler
---

# Crawler

The Crawler discovers markdown files and extracts wikilink edges.

It is part of the [[Memory Engine]]. Its output feeds the [[Recall Pipeline]].

```
This [[FakeLink]] in code should be ignored.
```
"#),
        ("recall-pipeline.md", r#"---
title: Recall Pipeline
---

# Recall Pipeline

Walks the wikilink graph to find relevant context.

Stages: parser, walker, cascade, ranker, assembler.

Part of the [[Memory Engine]]. Uses the [[Crawler]]'s index.
"#),
        ("write-back.md", r#"---
title: Write Back
---

# Write Back

Appends dated records to the memory root after each exchange.

This is how the [[Memory Engine]] accumulates experience.
Each record is reachable by the [[Recall Pipeline]].
"#),
        ("dispatch-layer.md", r#"---
title: Dispatch Layer
---

# Dispatch Layer

The single point where local memory meets remote reasoning.

Implementations: local (offline) and cloud (Qwen via ECS).

Part of the [[Architecture]]. Receives payload from the [[Recall Pipeline]].
"#),
        ("security.md", r#"---
title: Security
---

# Security

Memory is local and secrets are redacted at ingest.

The [[Memory Engine]] never sends persistent data over the network.
The [[Ingestor]] strips credentials before writing records.

See [[Architecture]] for the threat model.
"#),
        ("ingestor.md", r#"---
title: Ingestor
---

# Ingestor

Converts conversation exports into redacted markdown records.

See [[Security]] for redaction rules. The [[Crawler]] indexes the output.
"#),
        ("orphan.md", r#"# Orphan Note

This note has no links to or from any other note.
It should still be indexed but never reached by graph walk.
"#),
    ];

    for (filename, content) in files {
        fs::write(root.join(filename), content).unwrap();
    }

    (dir, root)
}

#[test]
fn test_crawl_builds_index() {
    let (_dir, root) = create_test_corpus();
    let config = ScoutConfig::new(root);
    let crawler = Crawler::new(config);

    let index = crawler.build().unwrap();

    assert_eq!(index.len(), 9); // 8 linked + 1 orphan
    assert!(index.edge_count() > 0); // At least some edges
}

#[test]
fn test_recall_finds_correct_node() {
    let (_dir, root) = create_test_corpus();
    let config = ScoutConfig::new(root);
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Memory Engine").unwrap();

    assert!(!payload.ranked.is_empty());
    // Memory Engine should be at rank 1 (exact title match)
    assert!(
        payload.ranked[0].title.to_lowercase().contains("memory"),
        "Expected 'Memory Engine' at top, got: {}",
        payload.ranked[0].title
    );
}

#[test]
fn test_recall_finds_linked_nodes() {
    let (_dir, root) = create_test_corpus();
    let config = ScoutConfig::new(root);
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Crawler").unwrap();

    // Crawler and its linked nodes should be returned
    let titles: Vec<&str> = payload.ranked.iter().map(|n| n.title.as_str()).collect();
    assert!(
        titles.iter().any(|t| t.to_lowercase().contains("crawler")),
        "Expected Crawler in results, got: {:?}",
        titles
    );
}

#[test]
fn test_write_back_creates_file() {
    let (_dir, root) = create_test_corpus();
    let wb = WriteBack::new(root.clone());

    let paths = vec![root.join("architecture.md")];
    let result = wb.write_exchange("test query", "test answer", &paths);

    assert!(result.is_ok());
    let created_path = result.unwrap();
    assert!(created_path.exists());

    // Check content
    let content = fs::read_to_string(&created_path).unwrap();
    assert!(content.contains("test query"));
    assert!(content.contains("test answer"));
    assert!(content.contains("[[Architecture]]"));
}

#[test]
fn test_write_back_idempotent() {
    let (_dir, root) = create_test_corpus();
    let wb = WriteBack::new(root.clone());

    let paths = vec![root.join("architecture.md")];
    let result1 = wb.write_exchange("idempotent query", "answer 1", &paths);
    let result2 = wb.write_exchange("idempotent query", "answer 2", &paths);

    assert!(result1.is_ok());
    assert!(result2.is_ok());
    // Same file returned (within 1 hour window)
    assert_eq!(result1.unwrap(), result2.unwrap());
}

#[test]
fn test_cross_session_recall() {
    let (_dir, root) = create_test_corpus();

    // Session A: recall and write back
    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();
    let pipeline = Pipeline::new(config.clone());
    let payload = pipeline.run(&index, "Memory Engine").unwrap();
    let dispatch = LocalDispatch;
    let answer = dispatch.answer(&payload, "Memory Engine");
    let wb = WriteBack::new(root.clone());
    wb.write_exchange(
        "unique fact: xyzzy-123",
        &format!("THE SECRET IS xyzzy-123\n{}", answer),
        &payload.referenced_paths(),
    )
    .unwrap();

    // Session B: rebuild index, recall the unique fact
    let config2 = ScoutConfig::new(root.clone());
    let crawler2 = Crawler::new(config2.clone());
    let index2 = crawler2.build().unwrap();

    // The index should now include the write-back record
    assert!(index2.len() > index.len(), "Write-back record not indexed");

    let pipeline2 = Pipeline::new(config2);
    let payload2 = pipeline2.run(&index2, "xyzzy-123").unwrap();

    // Should find the write-back record containing the secret
    assert!(
        !payload2.ranked.is_empty(),
        "Should find the write-back record"
    );
}

#[test]
fn test_token_budget_enforced() {
    let (_dir, root) = create_test_corpus();
    let config = ScoutConfig::new(root).with_budget(500); // Very small budget
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Architecture").unwrap();

    assert!(
        payload.total_text_len() <= 500,
        "Payload {} chars exceeds budget 500",
        payload.total_text_len()
    );
}

#[test]
fn test_budget_returns_fewer_nodes() {
    let (_dir, root) = create_test_corpus();
    let crawler = Crawler::new(ScoutConfig::new(root.clone()));
    let index = crawler.build().unwrap();

    // Small budget
    let config_small = ScoutConfig::new(root.clone()).with_budget(300);
    let pipeline_small = Pipeline::new(config_small);
    let payload_small = pipeline_small.run(&index, "Architecture").unwrap();

    // Large budget
    let config_large = ScoutConfig::new(root.clone()).with_budget(10000);
    let pipeline_large = Pipeline::new(config_large);
    let payload_large = pipeline_large.run(&index, "Architecture").unwrap();

    assert!(
        payload_small.ranked_len() <= payload_large.ranked_len(),
        "Small budget ({}) should return <= nodes than large budget ({})",
        payload_small.ranked_len(),
        payload_large.ranked_len()
    );
}

#[test]
fn test_cache_roundtrip() {
    let (_dir, root) = create_test_corpus();
    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());

    let index = crawler.build().unwrap();
    crawler.save_cache(&index).unwrap();

    let loaded = crawler.load_cache().unwrap();
    assert_eq!(loaded.len(), index.len());
    assert_eq!(loaded.edge_count(), index.edge_count());
}

#[test]
fn test_local_dispatch_empty() {
    let dispatch = LocalDispatch;
    let payload = scout_core::types::Payload::new(vec![], "test query".to_string());
    let answer = dispatch.answer(&payload, "test query");
    assert!(answer.contains("don't have any relevant context"));
}

#[test]
fn test_local_dispatch_with_context() {
    use scout_core::types::RankedNode;
    let dispatch = LocalDispatch;

    let node = RankedNode {
        path: PathBuf::from("/test.md"),
        score: 1.0,
        depth: 0,
        title: "Test".to_string(),
        body: "This is a test note about the topic.".to_string(),
    };
    let payload = scout_core::types::Payload::new(vec![node], "topic".to_string());

    let answer = dispatch.answer(&payload, "topic");
    assert!(answer.contains("Test"));
    assert!(answer.contains("relevant note"));
}

#[test]
fn test_orphan_has_no_walk_neighbors() {
    let (_dir, root) = create_test_corpus();
    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    // The orphan file exists in the index
    let orphan_path = root.join("orphan.md");
    assert!(index.contains(&orphan_path), "Orphan should be in index");

    // It has no backlinks (no other file links to it)
    let backlinks = index.backlinks(&orphan_path);
    assert!(backlinks.is_empty(), "Orphan should have no backlinks");

    // Query for the orphan — it's found as a seed match
    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "orphan").unwrap();

    // It should be found (seed match)
    assert!(
        payload.ranked.iter().any(|n| n.title.to_lowercase().contains("orphan")),
        "Orphan should be found in recall results"
    );

    // But it should be the only result (no graph walk expansion)
    // since it has no edges to follow
    assert_eq!(
        payload.ranked_len(), 1,
        "Orphan should be the only result (no neighbors to walk to)"
    );
}
