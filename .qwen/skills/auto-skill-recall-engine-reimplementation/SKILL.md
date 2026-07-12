---
name: recall-engine-reimplementation
description: TDD approach to re-implement a Rust recall/retrieval engine — replace distance-only ranking with importance-based ranking, add timely forgetting, temporal queries, token budget, and backfill assembly
source: auto-skill
extracted_at: '2026-06-22T10:15:00.000Z'
---

# Recall Engine Re-Implementation

When re-implementing a recall/retrieval engine that previously used distance-only ranking, use this TDD-driven approach to close the gap with the design spec.

## Core principle: Structural recall, not statistical

Retrieval is a bounded walk of a hand-authored `[[wikilink]]` graph — no embeddings, no vector DB, no sidecar database, no model weights, no ANN index. These five Laws are non-negotiable.

## Implementation order (6 changes, one atomic commit each)

### CHANGE 1 (highest priority): Replace distance-only ranking with importance ranking

**Before:** `score = decay^depth` — ranks purely by graph hop-distance ("nearest node wins").

**After:** `score = signal_strength × backlink_mass × recency × decay^depth` where:
- `signal_strength` — derived from seed match confidence (1.0 → 4.0, 0.8 → 3.0, 0.5 → 2.0, 0.3 → 1.0)
- `backlink_mass` — `index.backlinks(path).len() + 1` (PageRank-proxy: heavily-linked notes rank higher)
- `recency` — exponential decay from file mtime: `floor + (1-floor) × 0.5^(age/half_life)`
- `decay^depth` — kept as mild distance dampener only (importance terms should dominate)

**Config fields:** Add `recency_half_life_days` (default 30) and `recency_floor` (default 0.25) to config.

**Test:** A heavily-backlinked, recently-modified note at depth 1 must outrank a leaf with no backlinks and old mtime at depth 0. Assert ordering, not just "it runs."

**Walk carries seed confidence:** The BFS walk must carry `seed_confidence` through visited nodes so the ranker can compute signal_strength. Return type changes from `Vec<(PathBuf, usize)>` to `Vec<(PathBuf, usize, f64)>`.

### CHANGE 2: Timely forgetting

The recency_weight from CHANGE 1 is the mechanism. Add tests proving:
1. Given two otherwise-equal notes, the older one ranks lower
2. Past a staleness threshold with tight budget, the older note falls out of the assembled slice entirely

Do NOT build a Daily→Weekly→Yearly compaction cascade — recency-by-mtime is sufficient.

### CHANGE 3: Temporal query understanding

**Phrase-table based, no NLP, no model.** Detect a small set of temporal phrases:
- `today`, `yesterday`, `this week`, `last week`, `this month`
- `X days ago` (digit or word numbers: "two days ago", "3 days ago")
- `a couple of days ago`

Map to a `[start_date, end_date]` window. When detected, scan all nodes for dated notes (filename `YYYY-MM-DD` prefix or frontmatter `date:` field) and add matching nodes as seeds (confidence ~0.6).

**Test:** "what did I do yesterday" surfaces a note dated yesterday that is NOT wikilink-reachable from the query terms.

### CHANGE 4: Assembler backfill

**Before:** Greedy first-fit that STOPS when the next body exceeds budget.

**After:** Skip the over-budget node but KEEP scanning, letting smaller lower-ranked notes backfill the remaining budget. Preserve descending-score order for what IS included.

**Test:** With a budget that fits notes #1 and #3 but not the large #2, assert the slice contains #1 and #3.

### CHANGE 5: Token-based budget

Count tokens via `chars / 4` ceiling (pure function, no tokenizer dependency). Default ~2000 tokens. Update the assembler and `--format json` output (keep `total_chars` but add `token_estimate`).

**Test:** Token estimate equals `chars/4` ceiling; budget enforced in tokens.

### CHANGE 6: Provenance honesty

If the engine is a clean re-implementation (not code reuse), fix all claims of "carved out of" or "reuses" to "re-implements the design." The code shares no crates with the original.

### CHANGE 7: [[wikilink]] in query = strongest seed pointer

**Principle:** An explicit `[[wikilink]]` in the user's query is a **directed reference** — they're pointing at a specific node. This must outrank everything, including high-backlink hub neighbors.

**Implementation:**
1. Extract `[[wikilink]]` targets FIRST (before title matching) using a cached regex `\[\[([^\]]+)\]\]`
2. Resolve with `index.resolve_exact()` — no substring matching for explicit pointers
3. Exact match → confidence 1.2 (signal band 5.0)
4. Title-contains fallback (e.g. `[[Orbis]]` → "Religions of Orbis") → confidence 1.05
5. Apply a 1000× seed bonus in scoring: `if confidence > 1.0 && depth == 0 { score *= 1000.0 }`

**The seed bonus only fires for explicit wikilink matches** — not for regular title matches (confidence 1.0) or resolved links (0.8). This ensures `[[Architecture]]` always outranks "architecture" as a bare word.

**Add `resolve_exact()` to Index:** Exact match + .md variant only — no partial/substring. The regular `resolve()` still does partial matching for bare-word queries.

**Tests:**
- `[[Architecture]]` query ranks Architecture first over a note titled "Arch" (which matches by body substring)
- `[[Deployment]]` scores higher than bare "Deployment" for the same target node

### CHANGE 8: Wikilink-directed recall — direct node + backfill

When a `[[wikilink]]` appears in the query, the targeted node is **ALWAYS** included first regardless of budget. If the body exceeds the token budget, it's truncated at a paragraph/sentence/word boundary (with `[... truncated to fit context window ...]` suffix). Remaining budget fills with connected neighbors.

**Two-pass assembly:**
1. First pass: wikilink seeds (confidence > 1.0, depth 0) always included — truncated if needed
2. Second pass: neighbors backfill remaining budget (CHANGE 4 behavior preserved)

## Key gotchas

- **Hyphens in wikilink targets:** When cleaning query words for seed matching, trim leading/trailing punctuation but KEEP internal hyphens and underscores (`xyzzy-ingest-42` must not become `xyzzyingest42`)
- **Stopwords filter:** Common English words ("about", "the", "is", "what") should not become seed matches — they match noise titles on large heterogeneous corpora. Filter them out before title/wikilink matching
- **Crawler diagnostics to stderr:** All `println!` status messages in the crawler must become `eprintln!` — otherwise hook stdout is corrupted with status text mixed with JSON
- **TokenBudget struct:** Rename `max_chars` → `max_tokens`; the `fits()` method converts chars to tokens internally via `chars_to_tokens()`
- **Payload carries token_estimate:** Add `token_estimate` field to Payload, computed at construction via `TokenBudget::chars_to_tokens(total_text_len)`
- **One commit per change:** Each change is atomic with its own test(s), commit message, and passes `cargo build + cargo test` independently
