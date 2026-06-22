---
title: G5-CLI-AmbientHook
type: "[[Goal]]"
status: open
milestone: "[[M01-Carve-Out-Scout]]"
created: 2026-06-20
---
# G5: CLI Binary + Ambient Recall Hook

The `scout` CLI surface: `--root`, subcommands, and the prompt-submit hook mechanism
for ambient recall.

## Deliverables

- `scout init --root <dir>` — first-run crawl
- `scout recall "<query>"` — run pipeline, print ranked slice (or full answer with local dispatch)
- `scout ingest <file>` — placeholder for M02 (no-op stub OK)
- Local/offline dispatch: a stub reasoning path (echo or simple template response)
- Prompt-submit hook script (shell-level) that calls `scout recall` and prepends output

## Acceptance Criteria

- [ ] `scout --help` shows available subcommands
- [ ] `scout init --root ./test-corpus` crawls and builds index
- [ ] `scout recall "some query"` returns a grounded answer from the corpus
- [ ] The shell hook script (`hooks/scout-pre-submit.sh` or equivalent) invokes
  recall and outputs a prepend block
- [ ] Local dispatch produces a coherent response (even if templated) — no external API call
