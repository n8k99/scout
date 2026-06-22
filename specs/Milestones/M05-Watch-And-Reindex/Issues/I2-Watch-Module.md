---
title: I2-Watch-Module
type: "[[Issue]]"
status: open
parent_milestone: "[[M05-Watch-And-Reindex]]"
parent_goal: "[[G1-Watch-Loop]]"
issue_number: 2
blocked_by: ["[[I1-Index-Update-Deindex]]"]
blocks: ["[[I3-CLI-Watch-Command]]"]
assigned: "Qwen"
created: 2026-06-21
---
# I2: Watch module with debounced event loop

Create the filesystem watch loop that watches the markdown root, classifies events,
debounces rapid-fire events, and patches the index incrementally.

## Implementation

New file: `crates/scout-core/src/watch.rs`

Add `notify = "8"` to `crates/scout-core/Cargo.toml`.

### `WatchLoop` struct
```rust
pub struct WatchLoop {
    index: Index,
    config: ScoutConfig,
    crawler: Crawler,  // for save_cache + discover_files skip list
}
```

### `start(&mut self) -> Result<()>`
1. Watch root directory recursively via `notify::RecommendedWatcher`
2. Collect events in a 500ms debounce window
3. Coalesce: same path with multiple events → single classified action
4. Skip non-markdown files, `.scout/`, and always-skip dirs (reuse skip list from `Crawler::discover_files`)
5. Classify events:
   - `Create` (file appeared) → `index.update_file(path)` (reads content)
   - `Modify` (file changed) → `index.update_file(path)` (reads content)
   - `Remove` (file gone) → `index.deindex_file(path)`
   - `Rename` → handled by notify as Remove + Create
6. Log: `+ added`, `~ updated`, `- removed` with path
7. Auto-save cache every 10 changes

### Debouncing logic
- Maintain a `HashMap<PathBuf, Vec<notify::Event>>` buffer
- On each tick (500ms), process all buffered paths
- Coalescing rules:
  - Remove + Create → Modify (rename case)
  - Create + Modify → Modify (file created then immediately written)
  - Modify + Modify → Modify (rapid edits)
  - Remove alone → Remove
  - Create alone → Create

## Acceptance Criteria

- [ ] `notify = "8"` added to scout-core dependencies
- [ ] WatchLoop::start() watches recursively, ignores non-markdown files
- [ ] Rapid events to same path (Create→Modify→Modify) coalesce into single update
- [ ] Integration test: temp dir with watcher, create/edit/delete files, verify index mutations
- [ ] Events to `.scout/` directory are silently ignored
- [ ] Events to skip-list directories (node_modules, target, .git, etc.) are silently ignored
