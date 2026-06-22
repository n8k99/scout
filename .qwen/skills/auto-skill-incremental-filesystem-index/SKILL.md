---
name: incremental-filesystem-index
description: Pattern for incremental filesystem watching with debounced index patching — add/update/delete methods on a graph index without full rebuilds
source: auto-skill
extracted_at: '2026-06-21T15:31:13.173Z'
---

# Incremental Filesystem Index Updates

When you have a cached index (graph, resolution map, etc.) built from files and need to keep it current without full rebuilds, follow this pattern.

## Core pattern

### 1. Index API: update + deindex methods

Add two methods to your `Index` struct:

**`update_file(&mut self, path, content, resolution)`** — upsert a single file:
- If node exists: remove old inverse links, old edges, old resolution entries
- Extract metadata (title, links) from content
- Insert/replace the node with new metadata
- Register new inverse links
- Re-resolve wikilinks → add new edges using the resolution map

**`deindex_file(&mut self, path)`** — remove a file entirely:
- Remove inverse link entries for this node's outgoing links
- Remove the node from `nodes`
- Remove all edges where path is source or target
- Remove path from all backlinks sets
- Clean resolution entries pointing to this path

### 2. Watch module with debouncing

```rust
use notify::{Event, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::time::Duration;

const DEBOUNCE_INTERVAL: Duration = Duration::from_millis(500);

fn classify(events: &[Event]) -> Option<&'static str> {
    use notify::EventKind;
    let mut has_create = false;
    let mut has_modify = false;
    let mut has_remove = false;
    for event in events {
        match event.kind {
            EventKind::Create(_) => has_create = true,
            EventKind::Modify(_) => has_modify = true,
            EventKind::Remove(_) => has_remove = true,
            _ => {}
        }
    }
    if has_remove && has_create { Some("modify") }       // rename
    else if has_create && has_modify { Some("modify") }  // create then write
    else if has_create { Some("create") }
    else if has_modify { Some("modify") }
    else if has_remove { Some("remove") }
    else { None }
}
```

Event loop: collect events into `HashMap<PathBuf, Vec<Event>>`, process on 500ms timeout, coalesce by path using `classify()`.

### 3. Signal-safe shutdown

- Watch loop runs in a separate thread with `Arc<AtomicBool>` stop signal
- Main thread polls the signal or uses `ctrlc::set_handler` in a helper thread
- `StopHandle::stop()` sets the signal, then joins the watch thread
- Watch thread saves cache before exiting (final flush)

## Key pitfalls

- **Resolution map staleness**: `update_file` needs a fresh resolution map — rebuild it from current `Index::nodes()` before each update, don't pass a stale snapshot
- **Partial writes**: filesystem events fire before file write completes — always re-read content on every Modify event, don't diff
- **notify API changes**: `notify` v8 uses `ModifyKind::Data(DataChange::Any)` not `ModifyDataKind`
- **Cross-crate visibility**: `parse_frontmatter_and_body` and similar helpers need `pub(crate)` if the watch module is in the same crate but different file
- **`Crawler` must derive `Clone`** if you pass it to the watch thread

## Dependencies

```toml
notify = { version = "8", features = ["serde"] }  # filesystem watching
ctrlc = "3"                                        # signal handling
```

## Testing

- Unit test `classify()` with all event combinations (create, modify, remove, rename)
- Unit test `update_file` adds node correctly, `deindex_file` removes node + edges
- Integration test: temp dir + watcher, create/modify/delete files, assert index mutations within debounce window
