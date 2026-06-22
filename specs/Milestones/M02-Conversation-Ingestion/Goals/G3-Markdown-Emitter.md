---
title: G3-Markdown-Emitter
type: "[[Goal]]"
status: open
milestone: "[[M02-Conversation-Ingestion]]"
created: 2026-06-20
---
# G3: Dated/Wikilinked Markdown Emitter

Convert parsed, redacted transcripts into dated `YYYY-MM-DD - <slug>.md` notes
with `[[wikilinks]]` — in the exact format the M01 crawler already indexes.

## Deliverables

- Title derivation from first user message or conversation summary
- Slug generation for filename
- Dated note with frontmatter + conversation body + wikilinks
- Idempotent: re-running over same file does not duplicate records

## Acceptance Criteria

- [ ] Output filename matches `YYYY-MM-DD - <slug>.md`
- [ ] Frontmatter includes `date`, `type: "[[Ingested]]"`, `source`
- [ ] Body has speaker-labeled messages (e.g. `**User:**`, `**Assistant:**`)
- [ ] Wikilinks are extracted from conversation content and included in Tags
- [ ] Idempotent: same input file → same output file (overwrites, no duplicate)
