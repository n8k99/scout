---
title: M05-Watch-And-Reindex
type: "[[Milestone]]"
icon: 👁️
Lifestage: "🌱 Seed"
status: open
assigned: "Qwen"
project: "[[Scout MVP]]"
parent_project: "[[Scout MVP]]"
domain: "[[The Commons]]"
owner: "[[Nathan]]"
description: "Watch the filesystem for changes and incrementally update the index — no full rebuild required."
priority: medium
repository: "https://github.com/n8k99/scout"
created: 2026-06-21
updated: 2026-06-21
tags: [watch, incremental, index, filesystem]
---
# 👁️ M05 — Watch + Re-index

## Objective

After an initial full crawl (or cache load), watch the markdown root directory for file
changes and incrementally patch the index. Creating, modifying, or deleting a `.md` file
should update the index within ~1s without a full rebuild. The cache is saved periodically
and on graceful shutdown.

## Success Criteria

- [ ] `scout watch --root <dir>` loads or builds full index, then watches for changes
- [ ] Creating a new `.md` file → index gains a node + resolves its wikilinks within ~1s
- [ ] Modifying a `.md` file → index updates node metadata (title, links) and re-resolves edges
- [ ] Deleting a `.md` file → index removes node + all associated edges/backlinks
- [ ] Index cache is saved periodically (every N changes) and on graceful shutdown (Ctrl+C)
- [ ] Non-markdown files, `.scout/`, and skip-list directories are ignored by the watcher
- [ ] `cargo tree` shows no new heavyweight dependencies — `notify` is the only addition

## Context

**Project:** [[Scout MVP]]
**Domain:** [[The Commons]]
**Assigned:** Qwen

The architecture spec (`Scout.md` §Components) calls out "Watch + re-index" as a required
capability: *"On file change, incrementally update the index (VaultIndex::update /
index_file / deindex_file already exist)."* The parent `bastion-vault` crate had these
methods but they were not ported into the standalone Scout. This milestone implements
the incremental update path from scratch, using the `notify` crate for filesystem events.

The initial crawl remains a full parallel build (fast in release mode); subsequent
changes are handled as deltas.

## Expected Goals

- `Index::update_file()` and `Index::deindex_file()` methods for incremental patching
- Watch module with debounced event loop (500ms coalescing window)
- `scout watch` CLI subcommand — foreground daemon with change logging
- Periodic cache save + graceful shutdown flush

## Notes

The `notify` crate (v8) provides cross-platform filesystem watching with a recommended
backend per OS. Debouncing is handled manually (collect events in a 500ms window,
coalesce duplicates) rather than using a separate debounce crate.
