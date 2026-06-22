---
title: G3-Recall-Pipeline
type: "[[Goal]]"
status: open
milestone: "[[M01-Carve-Out-Scout]]"
created: 2026-06-20
---
# G3: Recall Pipeline (Parser → Walker → Cascade → Ranker → Assembler)

The core retrieval engine. Given a user query, walk the wikilink graph to find
relevant nodes, rank them by signal, and assemble a token-budgeted payload.

## Deliverables

- **Parser:** extract seed terms/entities from a query string
- **Walker:** bounded BFS/DFS from seed nodes through wikilink edges
- **Cascade:** tier scoring (direct hit > 1-hop > 2-hop), decay for depth
- **Ranker:** signal-based ranking with configurable `TokenBudget`
- **Assembler:** produce `Payload` struct (ranked slice + persona)

## Acceptance Criteria

- [ ] A query mentioning a wikilink target returns that node at rank 1
- [ ] A query mentioning a concept linked from node A returns A before unrelated nodes
- [ ] The ranker respects `TokenBudget` — assembled payload text length ≤ budget
- [ ] Pipeline is deterministic for the same query + index state
- [ ] `Payload` struct contains: ranked nodes, their text, and per-node scores
