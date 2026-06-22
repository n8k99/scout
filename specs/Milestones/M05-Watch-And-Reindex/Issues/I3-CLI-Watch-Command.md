---
title: I3-CLI-Watch-Command
type: "[[Issue]]"
status: open
parent_milestone: "[[M05-Watch-And-Reindex]]"
parent_goal: "[[G1-Watch-Loop]]"
issue_number: 3
blocked_by: ["[[I2-Watch-Module]]"]
blocks: []
assigned: "Qwen"
created: 2026-06-21
---
# I3: CLI `scout watch` subcommand + cache persistence

Wire the watch loop into the CLI as a foreground daemon subcommand with signal
handling for graceful shutdown.

## Implementation

In `crates/scout-cli/src/main.rs`:

### New `Commands::Watch` variant
```rust
Watch {
    #[arg(short, long)]
    root: PathBuf,
}
```

### Flow
1. `load_or_build` the index (full crawl or cache load)
2. Create `WatchLoop` with the index
3. Install Ctrl+C (SIGINT) handler → flush cache, exit cleanly
4. Call `watch_loop.start()` — runs in foreground until interrupted
5. Log each change: `+ added path.md`, `~ updated path.md`, `- removed path.md`

### Signal handling
Use `ctrlc::set_handler` (add `ctrlc = "3"` to scout-cli `Cargo.toml`):
- On SIGINT/SIGTERM: save current index to cache, print summary, exit 0

## Acceptance Criteria

- [ ] `scout watch --help` shows usage
- [ ] `scout watch --root ./test` starts watching, logs "watching ./test ..."
- [ ] Ctrl+C saves cache, prints "saved index: N nodes, M edges", exits 0
- [ ] File changes in watched directory appear in log within ~1s
- [ ] README quickstart updated with `scout watch` example
