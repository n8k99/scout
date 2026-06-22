---
title: G02-CLI-Hook-Protocol
type: "[[Goal]]"
parent_milestone: "[[M06-Harness-Plugin]]"
project: "[[Scout]]"
status: open
assigned: "Qwen"
---
# G02: CLI Hook Protocol

Add machine-parseable output to the scout CLI so non-Rust harnesses can integrate
via subprocess calls.

## Acceptance Criteria

- [ ] `scout recall --format json` outputs structured JSON with ranked nodes
- [ ] JSON schema includes: query, nodes[] (path, title, score, depth, body),
      total_chars, node_count
- [ ] `scout writeback --query "..." --answer "..." --root <path>` persists the
      exchange as dated markdown
- [ ] Exit code 0 on success, non-zero on failure (for hook error handling)
- [ ] Default `scout recall` (no --format flag) unchanged — human-readable output
      preserved for backward compatibility

## Issues

- I06: Add --format flag to recall subcommand
- I07: Implement JSON serialization of recall results
- I08: Add writeback subcommand to CLI
- I09: Wire writeback to WriteBack engine
