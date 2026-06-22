---
title: G1-Transcript-Parsers
type: "[[Goal]]"
status: open
milestone: "[[M02-Conversation-Ingestion]]"
created: 2026-06-20
---
# G1: Transcript Parsers

Parse conversation exports from two formats into structured transcript data
(messages with roles, timestamps, and content).

## Deliverables

- Generic JSONL/JSON agent transcript parser
- ChatGPT-style export parser (JSON array of messages)
- Common `TranscriptMessage` struct with role, content, timestamp
- Parser trait so new formats can be added later

## Acceptance Criteria

- [ ] JSONL parser handles `{ "role": "user", "content": "...", "timestamp": "..." }` lines
- [ ] JSON parser handles `[{ "role": "...", "content": "..." }]` array format
- [ ] ChatGPT export parser handles the `mapping` structure with message nodes
- [ ] All parsers produce the same `Vec<TranscriptMessage>` output
- [ ] Unknown format returns a clear error (not a panic)
