---
title: G1-Watch-Loop
type: "[[Goal]]"
status: open
parent_milestone: "[[M05-Watch-And-Reindex]]"
project: "[[Scout MVP]]"
assigned: "Qwen"
created: 2026-06-21
---
# G1: Watch Loop — Incremental Index Updates

Watch the markdown root for filesystem changes and patch the index incrementally
without a full rebuild.

## Deliverables

- `Index::update_file()` — upsert a node: extract metadata, rebuild inverse links, re-resolve edges
- `Index::deindex_file()` — remove a node: strip edges (source+target), clean backlinks, resolution, inverse_links
- Watch module with debounced event loop (500ms coalescing window)
- `scout watch` CLI subcommand — foreground daemon with change logging
- Periodic cache save + graceful shutdown flush (Ctrl+C)

## Acceptance Criteria

- [ ] Unit test: `update_file` adds a new node with correct title, links, resolution entries
- [ ] Unit test: `update_file` on existing node updates metadata and edges
- [ ] Unit test: `deindex_file` removes node, all edges (as source and target), backlinks, resolution entries
- [ ] Integration test: start watcher on temp dir, create/modify/delete files, verify index changes within 1s
- [ ] `scout watch --help` prints usage
- [ ] `scout watch --root ./test` runs and logs `+ added`, `~ updated`, `- removed` per change
- [ ] Index cache saved on Ctrl+C with correct node/edge counts
