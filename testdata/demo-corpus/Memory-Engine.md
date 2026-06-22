---
title: Memory Engine
---

# Memory Engine

The Memory Engine is the core of Atlas. It crawls a directory of markdown, extracts
`[[wikilink]]` edges, and builds a resolution map + backlink index.

## Components

- **Crawler** — discovers files, extracts links, builds the graph
- **Recall Pipeline** — parser → walker → cascade → ranker → assembler
- **Write-Back** — appends dated records after each exchange

The engine has zero vector/embedding dependencies. Retrieval is a bounded walk of
the wikilink graph — see [[Why No Vectors]].

The Memory Engine connects to the [[Dispatch Layer]] for reasoning and to
[[Ingestor]] for conversation ingestion.
