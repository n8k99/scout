---
title: Ingestor
---

# Ingestor

The Ingestor converts conversation exports into dated, redacted markdown records.

Input formats:
- Agent JSON/JSONL transcripts
- Common chat exports (ChatGPT format)

The Ingestor strips boilerplate and redacts secrets before writing. Output records
go into the memory root and are indexed by the [[Crawler]] like any other note.

See [[Security]] for the redaction rules.
