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
use std::time::{Duration, SystemTime};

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
    let config = ScoutConfig::new(root).with_budget(500); // 500 tokens ≈ 2000 chars
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Architecture").unwrap();

    assert!(
        payload.token_estimate() <= 500,
        "Payload {} tokens exceeds budget 500 (chars: {})",
        payload.token_estimate(),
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

// ============================================================================
// CHANGE 1 tests: Importance ranking (backlink_mass + recency dominate depth)
// ============================================================================

/// Sets the modification time of a file to a specific point in the past.
fn set_file_mtime(path: &PathBuf, age: Duration) {
    let mtime = SystemTime::now().checked_sub(age).unwrap();
    let mtime_std = std::time::SystemTime::from(mtime);
    let ft = fs::FileTimes::new().set_modified(mtime_std);
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_times(ft).unwrap();
}

/// Builds a corpus designed to test importance vs distance ranking.
///
/// Structure:
///   Leaf (old, no backlinks) → Hub (recent, many backlinks from spokes)
///   spoke1, spoke2, spoke3, spoke4, spoke5 all link to Hub
///
/// Query "Leaf" makes Leaf a seed at depth 0, Hub at depth 1.
/// With distance-only ranking: Leaf (1.0) > Hub (0.5)
/// With importance ranking:    Hub (high backlink + recent) > Leaf (0 backlinks + old)
fn create_importance_corpus() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // Leaf: old, no backlinks, links to Hub
    fs::write(
        root.join("leaf.md"),
        r#"---
title: Leaf
---

# Leaf

A fresh, irrelevant leaf with no incoming links.

It links to [[Hub]].
"#,
    )
    .unwrap();

    // Hub: the important note that should rank higher despite being depth 1
    fs::write(
        root.join("hub.md"),
        r#"---
title: Hub
---

# Hub

The central hub that many notes link to.

This is the important note about the topic.
"#,
    )
    .unwrap();

    // 5 spoke notes, all linking to Hub → gives Hub 5 backlinks
    for i in 1..=5 {
        fs::write(
            root.join(format!("spoke{}.md", i)),
            &format!(
                r#"---
title: Spoke {}
---

# Spoke {}

A spoke note that links to the [[Hub]].
"#,
                i, i
            ),
        )
        .unwrap();
    }

    // Make Leaf old (30 days ago) and Hub recent (now)
    set_file_mtime(&root.join("leaf.md"), Duration::from_secs(30 * 24 * 3600));
    // Hub is already recent (just written)

    (dir, root)
}

/// CHANGE 1 test: A heavily-backlinked, recently-modified note at depth 1
/// must outrank a freshly-irrelevant leaf at depth 0.
#[test]
fn test_importance_ranking_hub_over_leaf() {
    let (_dir, root) = create_importance_corpus();
    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    // Verify setup: Hub has many backlinks, Leaf has none
    let hub_backlinks = index.backlinks(&root.join("hub.md"));
    let leaf_backlinks = index.backlinks(&root.join("leaf.md"));
    assert!(
        hub_backlinks.len() > leaf_backlinks.len(),
        "Hub should have more backlinks ({}) than Leaf ({})",
        hub_backlinks.len(),
        leaf_backlinks.len()
    );

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Leaf").unwrap();

    assert!(!payload.ranked.is_empty(), "Should return results for 'Leaf'");

    // Find the positions of Hub and Leaf in the ranked results
    let leaf_pos = payload
        .ranked
        .iter()
        .position(|n| n.title == "Leaf");
    let hub_pos = payload
        .ranked
        .iter()
        .position(|n| n.title == "Hub");

    assert!(leaf_pos.is_some(), "Leaf should be in results");
    assert!(hub_pos.is_some(), "Hub should be in results");

    let leaf_pos = leaf_pos.unwrap();
    let hub_pos = hub_pos.unwrap();

    assert!(
        hub_pos < leaf_pos,
        "Hub (backlink-rich, recent) must outrank Leaf (no backlinks, old). \
         Hub is at position {}, Leaf is at position {}. \
         Hub score: {:.3}, Leaf score: {:.3}",
        hub_pos,
        leaf_pos,
        payload.ranked[hub_pos].score,
        payload.ranked[leaf_pos].score,
    );
}

// ============================================================================
// CHANGE 2 tests: Timely forgetting — stale notes fall out of the slice
// ============================================================================

/// CHANGE 2 test: Given two otherwise-equal notes, the older one ranks lower
/// and, past a staleness threshold, falls out of the assembled budget slice.
#[test]
fn test_timely_forgetting_stale_note_ranks_lower() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // Two notes with identical structure (no backlinks, same depth via same seed)
    fs::write(
        root.join("recent.md"),
        r#"---
title: Recent
---

# Recent

This note was just created.
"#,
    )
    .unwrap();

    fs::write(
        root.join("ancient.md"),
        r#"---
title: Ancient
---

# Ancient

This note is very old.
"#,
    )
    .unwrap();

    // Make ancient really old (365 days)
    set_file_mtime(&root.join("ancient.md"), Duration::from_secs(365 * 24 * 3600));
    // recent.md is fresh

    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    // Query matches both titles partially — both are seeds at depth 0
    let payload = pipeline.run(&index, "recent ancient").unwrap();

    assert!(!payload.ranked.is_empty());

    let recent_pos = payload.ranked.iter().position(|n| n.title == "Recent");
    let ancient_pos = payload.ranked.iter().position(|n| n.title == "Ancient");

    assert!(recent_pos.is_some(), "Recent note should be in results");
    assert!(ancient_pos.is_some(), "Ancient note should be in results (not fully forgotten yet)");

    // Recent must outrank ancient (same backlinks=0, same depth=0, different recency)
    assert!(
        recent_pos.unwrap() < ancient_pos.unwrap(),
        "Recent note must outrank ancient note. Recent pos: {}, Ancient pos: {}",
        recent_pos.unwrap(),
        ancient_pos.unwrap()
    );
}

/// CHANGE 2 test: With a tight budget, the stale note falls out of the slice entirely.
/// The recent note's higher score puts it first; the ancient note is pushed out.
#[test]
fn test_timely_forgetting_falls_out_of_slice() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // Two notes, same structure
    fs::write(
        root.join("fresh.md"),
        r#"---
title: Fresh
---

# Fresh

This is a freshly created note with some content that takes up space.
It has a few lines of text so the body is not trivially small.
"#,
    )
    .unwrap();

    fs::write(
        root.join("stale.md"),
        r#"---
title: Stale
---

# Stale

This is a stale note with identical content length to keep things fair.
It has a few lines of text so the body is not trivially small.
"#,
    )
    .unwrap();

    // Make stale really old (2 years — well past recency_half_life of 30 days)
    set_file_mtime(&root.join("stale.md"), Duration::from_secs(730 * 24 * 3600));

    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    // Budget that fits one note but not two — each note body is the full file content
    // (frontmatter + title + body text ≈ 150-200 chars each ≈ 38-50 tokens each)
    // 60 tokens ≈ 240 chars — fits one note (~150 chars / ~38 tokens) but not two (~300 chars / ~75 tokens)
    let budget_tokens = 60;
    let config_tight = ScoutConfig::new(root.clone())
        .with_budget(budget_tokens);
    let pipeline = Pipeline::new(config_tight);
    let payload = pipeline.run(&index, "fresh stale").unwrap();

    // Only the fresh note should be in the slice (stale fell out due to budget)
    let has_fresh = payload.ranked.iter().any(|n| n.title == "Fresh");
    let has_stale = payload.ranked.iter().any(|n| n.title == "Stale");

    assert!(has_fresh, "Fresh note should be in results with tight budget");
    assert!(!has_stale,
        "Stale note should fall out of slice with tight budget due to recency penalty. \
         Scores: fresh={:.3}, stale={:.3}",
        payload.ranked.iter().find(|n| n.title == "Fresh").map(|n| n.score).unwrap_or(0.0),
        payload.ranked.iter().find(|n| n.title == "Stale").map(|n| n.score).unwrap_or(0.0),
    );
}

// ============================================================================
// CHANGE 3 tests: Temporal query understanding
// ============================================================================

/// CHANGE 3 test: "what did I do yesterday" surfaces a note dated yesterday
/// that is NOT wikilink-reachable from the query terms.
#[test]
fn test_temporal_query_yesterday_surfaces_dated_note() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // A note dated yesterday (not linked to anything)
    let yesterday = chrono::Local::now() - chrono::Duration::days(1);
    let yesterday_str = yesterday.format("%Y-%m-%d").to_string();
    let filename = format!("{} - meeting notes.md", yesterday_str);
    fs::write(
        root.join(&filename),
        &format!(
            r#"---
date: {}
type: "[[Meeting]]"
---

# Meeting Notes

The team discussed the [[Architecture]] redesign.
Unique temporal fact: TEMP-YESTERDAY-XYZ.
"#,
            yesterday.to_rfc3339()
        ),
    )
    .unwrap();

    // A note dated last week (should NOT be returned for "yesterday")
    let last_week = chrono::Local::now() - chrono::Duration::days(7);
    let last_week_str = last_week.format("%Y-%m-%d").to_string();
    fs::write(
        root.join(format!("{} - old notes.md", last_week_str)),
        &format!(
            r#"---
date: {}
---

# Old Notes

This is from last week.
"#,
            last_week.to_rfc3339()
        ),
    )
    .unwrap();

    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    // "yesterday" query should surface the yesterday-dated note
    // even though "yesterday" has no wikilink match to it
    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "what did I do yesterday").unwrap();

    // The yesterday-dated note should be in results
    let found_yesterday = payload.ranked.iter().any(|n| {
        n.path.to_string_lossy().contains(&yesterday_str)
    });

    assert!(
        found_yesterday,
        "Query 'yesterday' should surface the note dated {}. \
         Got {} results: {:?}",
        yesterday_str,
        payload.ranked.len(),
        payload.ranked.iter().map(|n| n.title.as_str()).collect::<Vec<_>>()
    );

    // The last-week note should NOT be in results (wrong temporal window)
    let found_last_week = payload.ranked.iter().any(|n| {
        n.path.to_string_lossy().contains(&last_week_str)
    });
    assert!(
        !found_last_week,
        "Query 'yesterday' should NOT include last week's note"
    );
}

// ============================================================================
// CHANGE 5 tests: Token-based budget (chars/4 estimate)
// ============================================================================

/// CHANGE 5 test: Token budget counts tokens (chars/4), not raw characters.
#[test]
fn test_token_budget_counts_tokens_not_chars() {
    let (_dir, root) = create_test_corpus();

    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Architecture").unwrap();

    // The token_estimate field should be present and approximately chars/4
    let token_estimate = payload.token_estimate();
    let chars = payload.total_text_len();
    let expected_tokens = (chars as f64 / 4.0).ceil() as usize;

    assert_eq!(
        token_estimate, expected_tokens,
        "Token estimate should be chars/4. Got {} tokens for {} chars (expected ~{})",
        token_estimate, chars, expected_tokens
    );
}

/// CHANGE 5 test: Token budget is configurable and enforced in tokens.
#[test]
fn test_token_budget_enforced_in_tokens() {
    let (_dir, root) = create_test_corpus();

    // 500 tokens = ~2000 chars
    let config = ScoutConfig::new(root.clone()).with_budget(500);
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    let pipeline = Pipeline::new(config);
    let payload = pipeline.run(&index, "Architecture").unwrap();

    let token_estimate = payload.token_estimate();
    assert!(
        token_estimate <= 500,
        "Payload {} tokens exceeds budget 500 (chars: {})",
        token_estimate,
        payload.total_text_len()
    );
}

// ============================================================================
// CHANGE 7 tests: Wikilink syntax in query = strongest seed pointer
// ============================================================================

/// CHANGE 7 test: A `[[wikilink]]` query must outrank a title substring match.
/// When the user explicitly writes [[Architecture]], that's a direct pointer
/// — stronger than "architecture" appearing in the query by substring.
#[test]
fn test_wikilink_query_is_strongest_seed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    // Two notes: "Arch" and "Architecture"
    fs::write(
        root.join("arch.md"),
        r#"---
title: Arch
---

# Arch

A short note. Architecture is mentioned in passing.
"#,
    )
    .unwrap();

    fs::write(
        root.join("architecture.md"),
        r#"---
title: Architecture
---

# Architecture

The main architecture design document.
"#,
    )
    .unwrap();

    let config = ScoutConfig::new(root.clone());
    let crawler = Crawler::new(config.clone());
    let index = crawler.build().unwrap();

    // Query with wikilink syntax — explicitly pointing at Architecture
    let pipeline = Pipeline::new(config.clone());
    let payload = pipeline.run(&index, "[[Architecture]]").unwrap();

    assert!(!payload.ranked.is_empty());

    // Architecture (the direct wikilink target) must be at rank 1
    assert_eq!(
        payload.ranked[0].title, "Architecture",
        "[[Architecture]] query should rank Architecture first. \
         Got: {} at rank 1 with score {:.3}",
        payload.ranked[0].title, payload.ranked[0].score
    );

    // The wikilink-targeted node should outrank "Arch" (which matches by substring "architecture" in body)
    if payload.ranked.len() > 1 {
        let arch_score = payload.ranked.iter()
            .find(|n| n.title == "Arch").map(|n| n.score).unwrap_or(0.0);
        let architecture_score = payload.ranked.iter()
            .find(|n| n.title == "Architecture").map(|n| n.score).unwrap_or(0.0);
        assert!(
            architecture_score > arch_score,
            "[[Architecture]] should outrank Arch. Architecture: {:.3}, Arch: {:.3}",
            architecture_score, arch_score
        );
    }
}

/// CHANGE 7 test: Bare word query ("architecture") vs wikilink query ("[[Architecture]]").
/// The wikilink version should produce a higher score for the same target node.
#[test]
fn test_wikilink_scores_higher_than_bare_word() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();

    fs::write(
        root.join("deployment.md"),
        r#"---
title: Deployment
---

# Deployment

How we deploy things.
"#,
    )
    .unwrap();

    let crawler = Crawler::new(ScoutConfig::new(root.clone()));
    let index = crawler.build().unwrap();

    // Bare word query
    let payload_bare = Pipeline::new(ScoutConfig::new(root.clone()))
        .run(&index, "Deployment").unwrap();
    let bare_score = payload_bare.ranked.iter()
        .find(|n| n.title == "Deployment").map(|n| n.score).unwrap_or(0.0);

    // Wikilink query
    let payload_wl = Pipeline::new(ScoutConfig::new(root.clone()))
        .run(&index, "[[Deployment]]").unwrap();
    let wl_score = payload_wl.ranked.iter()
        .find(|n| n.title == "Deployment").map(|n| n.score).unwrap_or(0.0);

    assert!(
        wl_score > bare_score,
        "[[Deployment]] (score {:.3}) must outrank bare 'Deployment' (score {:.3})",
        wl_score, bare_score
    );
}
