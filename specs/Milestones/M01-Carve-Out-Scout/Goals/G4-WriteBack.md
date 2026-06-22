---
title: G4-WriteBack
type: "[[Goal]]"
status: open
milestone: "[[M01-Carve-Out-Scout]]"
created: 2026-06-20
---
# G4: Write-Back Persistence

After each exchange, append a dated, wikilinked markdown record into the memory root
so future recall sessions can reach information introduced in prior sessions.

## Deliverables

- Write-back record format: `YYYY-MM-DD - <slug>.md` with frontmatter + exchange content
- Idempotent append (no duplicates for same exchange within a time window)
- Cross-session recall: a fact written in session A is found in session B

## Acceptance Criteria

- [ ] After a recall exchange, a new `.md` file appears in the memory root
- [ ] The file name matches `YYYY-MM-DD - <slug>.md` pattern
- [ ] The file contains `[[wikilinks]]` to relevant nodes from the exchange
- [ ] Running recall for the same query again does NOT duplicate the record
- [ ] A subsequent session's recall reaches a fact introduced ONLY in the prior write-back
