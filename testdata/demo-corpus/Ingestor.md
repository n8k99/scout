---
title: Ingestor
---

# Ingestor

The Ingestor converts past conversations into memory. It parses transcript exports
(JSONL, JSON array), cleans boilerplate, redacts secrets, and writes dated markdown
records into the memory root.

## Input Formats

- **JSONL** — line-delimited JSON: `{"role": "user", "content": "..."}`
- **JSON Array** — `[{ "role": "...", "content": "..." }]`

## Pipeline

1. Parse transcript
2. Strip system bootstrap messages
3. **Redact secrets** (see [[Security]])
4. Derive title from first user message
5. Write `YYYY-MM-DD - <slug>.md` with frontmatter and wikilinks

The output records are indexed by the [[Memory Engine]] like any other note. No
separate conversation store exists.

Part of the [[Architecture]]. Feeds into the [[Memory Engine]].
