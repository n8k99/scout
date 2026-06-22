---
name: harness-plugin
description: Pattern for exposing a Rust engine as a library crate, CLI hook protocol, and native Qwen Code integration so any agent harness can plug into ambient recall
source: auto-skill
extracted_at: '2026-06-22T09:22:28.091Z'
---

# Harness Plugin Pattern

When making a Rust engine pluggable into any CLI agent harness (Qwen, Claude, custom), use **three integration paths** that share the same underlying engine:

## 1. Library crate (Rust consumers)

Create a thin wrapper crate that exposes a single-handle API:

- **`RecallHandle`** struct — cheap to create, holds no network connections, `Send + Sync`
- Three methods: `recall(query)` → ranked nodes, `writeback(query, answer)` → persists exchange, `status()` → index stats
- Depends on the core engine crate; adds no heavy transitive dependencies
- Returns types that derive `Serialize` + `Deserialize` for interop

```rust
// Two-line integration for any Rust harness
let handle = RecallHandle::new(root);
let result = handle.recall(&prompt)?;
let context = result.context_text();  // inject into system prompt
```

## 2. CLI hook protocol (any language)

Add machine-parseable output to the existing CLI binary:

- **`--format json`** flag on the recall subcommand — outputs structured JSON to stdout
- **New `writeback` subcommand** — `scout writeback --query ... --answer ... --root ...`
- Default output (no flag) remains human-readable for backward compatibility
- Exit code 0 on success, non-zero on failure — suitable for hook error handling

```bash
# Recall → inject context before model sees prompt
json=$(scout recall "prompt" --root ~/notes --format json)

# After model answers → persist for future sessions
scout writeback --query "prompt" --answer "$answer" --root ~/notes
```

## 3. Qwen Code native integration (UserPromptSubmit hook)

For Qwen Code specifically, add a **`scout hook` subcommand** that speaks the native hook protocol:

- Reads Qwen Code's hook input JSON from stdin (contains `{ "prompt": "...", ... }`)
- Runs recall against the wikilink graph
- Emits the hook response JSON to stdout with `{ "decision": "allow", "hookSpecificOutput": { "additionalContext": "..." } }`
- All diagnostic output goes to `eprintln!` — stdout MUST be clean JSON only
- The release binary runs in ~180ms per call (well within the 30s hook timeout)

The hook script is a thin wrapper (4 lines, no python3 dependency):

```bash
#!/usr/bin/env bash
set -euo pipefail
SCOUT_BIN="${SCOUT_BIN:-/path/to/release/scout}"
SCOUT_ROOT="${SCOUT_ROOT:-$HOME}"
SCOUT_BUDGET="${SCOUT_BUDGET:-4000}"
exec "$SCOUT_BIN" hook --root "$SCOUT_ROOT" --budget "$SCOUT_BUDGET"
```

Register in `~/.qwen/settings.json`:

```json
{
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/path/to/hooks/qwen-recall-hook.sh",
            "name": "scout-recall",
            "timeout": 30000
          }
        ]
      }
    ]
  }
}
```

## Implementation order

1. Add `Serialize, Deserialize` derives to core engine types (`Payload`, `RankedNode`, etc.)
2. Create the wrapper crate with `RecallHandle` + unit tests
3. Add `--format json` to the CLI recall subcommand (guard with enum, default to text)
4. Add `writeback` CLI subcommand (wire to existing `WriteBack` engine)
5. Add `scout hook` subcommand (full Qwen Code hook protocol, native Rust)
6. Move crawler diagnostics to stderr (`eprintln!`) so hook stdout is clean JSON
7. Add workspace-level integration tests verifying library output matches CLI JSON output
8. Document all three paths in README

## Hook pattern (pseudocode for any harness)

```
on_prompt_submit(user_prompt):
    json = run("scout recall", user_prompt, "--format", "json", "--root", NOTES_ROOT)
    context = parse_json(json).nodes.map(format_node).join("\n")
    injected = f"--- SCOUT RECALL ---\n{context}\n--- END RECALL ---\n{user_prompt}"
    return model_answer(injected)

on_model_answer(user_prompt, answer):
    run("scout writeback", "--query", user_prompt, "--answer", answer, "--root", NOTES_ROOT)
```

## Key gotchas

- **Types need derives:** Core engine types (`Payload`, `RankedNode`, `SeedMatch`) must derive `serde::Serialize` + `serde::Deserialize` for JSON serialization — they were originally only `Debug + Clone`
- **Backward compatibility:** Default `--format text` must produce identical output to the pre-plugin CLI; only add JSON mode behind the flag
- **Index staleness:** A `RecallHandle` created before a `writeback` won't see the new file until recreated (or the index is updated). Tests must account for this by creating a new handle after writeback
- **Send + Sync assertion:** Add a compile-time test (`fn assert_send_sync<T: Send + Sync>() {}`) to ensure types are thread-safe for async harnesses
- **Stdout must be clean JSON for hooks:** All diagnostic output (`println!("Crawling...")`) MUST use `eprintln!` or go to stderr — otherwise the hook response JSON is corrupted with status messages
- **Release binary for hooks:** The hook fires on every prompt; use `cargo build --release` so startup is fast (~180ms vs 1.3s debug build)
- **`std::io::Read` trait needed:** For `std::io::stdin().read_to_string()` in the hook subcommand, the `Read` trait must be in scope
