---
title: Memory Engine
---

# Memory Engine

The Memory Engine is a [[wikilink]] graph crawler that builds an index from
markdown files. It powers the [[Architecture]] by providing local-first retrieval.

The engine uses:
- A [[Crawler]] to discover and parse markdown files
- A [[Recall Pipeline]] to walk the graph and rank results
- [[Write-Back]] to persist exchanges as new notes

The memory root is a simple directory of markdown files — no database, no vectors.
