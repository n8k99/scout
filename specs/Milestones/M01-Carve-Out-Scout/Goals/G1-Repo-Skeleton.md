---
title: G1-Repo-Skeleton
type: "[[Goal]]"
status: open
milestone: "[[M01-Carve-Out-Scout]]"
created: 2026-06-20
---
# G1: Repo Skeleton + Crate Structure

Set up the Cargo workspace with minimal, pure-Rust crates. No Bastion app config, no
external inference or vector dependencies.

## Deliverables

- `Cargo.toml` workspace root
- `scout-core` library crate (index, crawl, recall, write-back)
- `scout-cli` binary crate (CLI surface)
- MIT license confirmed at workspace root
- `cargo tree` contains zero vector/embedding/inference-runtime crates

## Acceptance Criteria

- [ ] `cargo build` succeeds from workspace root
- [ ] `cargo tree` shows no vector, embedding, ANN, or inference runtime dependencies
- [ ] `scout-core` and `scout-cli` are separate crates with clean API boundary
- [ ] No import or reference to Bastion settings, app config, or `bastion-*` modules
