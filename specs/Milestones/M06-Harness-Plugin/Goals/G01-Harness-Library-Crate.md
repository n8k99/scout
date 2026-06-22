---
title: G01-Harness-Library-Crate
type: "[[Goal]]"
parent_milestone: "[[M06-Harness-Plugin]]"
project: "[[Scout]]"
status: open
assigned: "Qwen"
---
# G01: scout-harness Library Crate

Create a new `scout-harness` crate in the workspace that exposes a single-handle
API for any Rust project to integrate Scout ambient recall.

## Acceptance Criteria

- [ ] `crates/scout-harness/` exists with `Cargo.toml` (depends on scout-core)
- [ ] `RecallHandle` struct with `new(root: PathBuf) -> Self`
- [ ] `handle.recall(query: &str) -> RecallResult` — runs full pipeline, returns
      ranked nodes with path, title, score, body
- [ ] `handle.writeback(query: &str, answer: &str) -> PathBuf` — persists exchange
- [ ] `handle.status() -> IndexStats` — node count, edge count, cache path
- [ ] All types are `Send + Sync` for use in async harnesses
- [ ] No new heavy transitive dependencies beyond scout-core's existing set

## Issues

- I01: Scaffold scout-harness crate with Cargo.toml
- I02: Implement RecallHandle with recall() method
- I03: Implement writeback() method
- I04: Implement status() method
- I05: Ensure RecallResult and IndexStats are Send + Sync
