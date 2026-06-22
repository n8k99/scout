---
title: I1-Index-Update-Deindex
type: "[[Issue]]"
status: open
parent_milestone: "[[M05-Watch-And-Reindex]]"
parent_goal: "[[G1-Watch-Loop]]"
issue_number: 1
blocked_by: []
blocks: ["[[I2-Watch-Module]]"]
assigned: "Qwen"
created: 2026-06-21
---
# I1: Index update_file() and deindex_file() methods

Add incremental update methods to `Index` so the watcher can patch the index
without a full rebuild.

## Implementation

In `crates/scout-core/src/types.rs`, add to `impl Index`:

### `update_file(&mut self, path: &Path, content: &str)`
1. If node exists at `path`: remove old inverse_links entries, remove old edges
2. Parse frontmatter + body → extract new title, wikilinks
3. Upsert node (replaces existing or creates new)
4. Register new inverse_links
5. Re-resolve all wikilinks → add new edges
6. Clean stale resolution entries (remove entries pointing to this path, re-add new ones)

### `deindex_file(&mut self, path: &Path)`
1. Remove node from `nodes`
2. Remove all inverse_links entries for this node's wikilinks
3. Remove all edges where this path is source or target
4. Remove this path from all backlinks sets
5. Clean resolution entries pointing to this path

Reuse `parse_frontmatter_and_body()` and `extract_links()` from `crawl.rs` — make
them `pub(crate)` if not already.

## Acceptance Criteria

- [ ] `update_file` on a new path adds node with correct title, links, resolution entries
- [ ] `update_file` on existing path updates title/links, removes stale edges, adds new ones
- [ ] `deindex_file` removes node — `index.get(path)` returns `None`
- [ ] `deindex_file` removes all edges where path was source or target
- [ ] `deindex_file` removes path from all backlinks sets
- [ ] `deindex_file` cleans resolution entries — `index.resolve(old_id)` returns `None`
- [ ] After update_file then deindex_file, index is equivalent to pre-update state
