---
title: G4-CLI-E2E
type: "[[Goal]]"
status: open
milestone: "[[M02-Conversation-Ingestion]]"
created: 2026-06-20
---
# G4: CLI Ingest Command + End-to-End Tests

Wire the ingest pipeline into the CLI and prove it works end-to-end.

## Deliverables

- `scout ingest <file> --root <dir>` — full ingest command (replaces M01 stub)
- Auto-format detection (JSONL vs JSON)
- End-to-end test: ingest → crawl → recall reaches a fact from the conversation

## Acceptance Criteria

- [ ] `scout ingest file.jsonl --root ./notes` creates dated markdown in the root
- [ ] `scout ingest file.json --root ./notes` works for JSON array format
- [ ] After ingesting, `scout init` picks up the new record
- [ ] A recall query for something stated ONLY in the ingested conversation
      returns it via graph walk
- [ ] No transcript content leaves the device during ingest (local-only)
