---
title: Why No Vectors
---

# Why No Vectors

Atlas deliberately avoids vector embeddings and vector databases. Here's why:

## The Problem with Vectors

Most memory agents embed your entire corpus and upload it to a cloud vector database.
Your memory lives in someone else's datacenter. Vector search also requires an
embedding model (extra dependency, extra runtime) and produces fuzzy results that
don't respect the author's intentional link structure.

## Our Approach

Atlas treats the `[[wikilink]]` graph *as* the database. Retrieval is a bounded BFS
through the graph starting from seed nodes. The graph walk respects the author's
intentional connections — if A links to B, that's a meaningful edge, not a cosine
similarity score.

## Benefits

- **No embeddings** — `cargo tree` has zero ML dependencies
- **No vector DB** — the markdown files *are* the database
- **Privacy** — nothing persistent leaves the device
- **Deterministic** — same query + index = same results

See the [[Memory Engine]] for implementation details. Part of the [[Architecture]].
