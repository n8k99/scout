---
title: G2-Synthetic-Corpus
type: "[[Goal]]"
status: open
milestone: "[[M04-Deploy-And-Prove]]"
created: 2026-06-20
---
# G2: Synthetic Persona Demo Corpus

Create a synthetic markdown corpus for demos — including ingested synthetic conversations.
The real user vault must never appear on any cloud machine.

## Deliverables

- 10-15 interconnected markdown notes for a synthetic persona
- 2-3 ingested synthetic conversation exports
- All notes have proper frontmatter and wikilinks
- Covers: architecture, deployment, security, memory, ingestion, dispatch

## Acceptance Criteria

- [ ] Corpus directory under `testdata/demo-corpus/` with 10-15 notes
- [ ] At least 30 wikilinks across all notes
- [ ] Graph has cycles and varied connectivity
- [ ] Includes ingested conversation records (synthetic JSONL → ingested)
- [ ] No real user data — all synthetic
