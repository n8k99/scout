---
name: wikilink-directed-recall
description: When a [[wikilink]] appears in a query, always include the targeted node first (truncate body if needed), then fill remaining budget with connected neighbors
source: auto-skill
extracted_at: '2026-06-23T18:22:16.414Z'
---

# Wikilink-Directed Recall

## Pattern

When a user submits a query containing `[[wikilink]]` syntax, the recall engine must:

1. **Extract wikilink targets** FIRST via regex `\[\[([^\]]+)\]\]` (handles pipe syntax `[[target|display]]`)
2. **Resolve exactly** via `index.resolve_exact(target)` — no substring matching for explicit pointers
3. **Fallback to word-boundary title match** if no exact hit — `ContainsWord` trait ensures "world" matches "The World" but not "worldbuilding"
4. **Assign highest confidence** (1.2 for exact, 1.05 for title-contains) to wikilink seeds

## Assembly: two-pass with truncation

The assembler uses two passes to guarantee wikilink targets appear in results:

**Pass 1 — Always include wikilink seeds:**
- If the wikilink-targeted node's body fits the budget, include it entirely
- If it exceeds the budget, **truncate at paragraph/sentence/word boundary** (in that order) and include the truncated body with a `[... truncated ...]` marker
- Even if the budget is fully consumed, the node still appears (with empty body) so the user knows what was targeted

**Pass 2 — Backfill neighbors:**
- Remaining budget fills with graph-walk neighbors in descending score order
- Skip over-budget nodes but keep scanning (backfill behavior from CHANGE 4)

## Confidence ladder

| Match type | Confidence | Signal band | Meaning |
|---|---|---|---|
| `[[wikilink]]` exact match | 1.2 | 5.0 | Explicit pointer — strongest |
| `[[wikilink]]` title-contains | 1.05 | 5.0 | Fallback when no exact node exists |
| Title substring match | 1.0 | 4.0 | Strong |
| Resolved link target | 0.8 | 3.0 | Good |
| Inverse link match | 0.5 | 2.0 | Moderate |
| Fallback title/ID | 0.3 | 1.0 | Weak |

## Wikilink seed bonus

Nodes that are direct wikilink targets (confidence > 1.0 at depth 0) get a **1000× score multiplier** so they always outrank high-backlink neighbors. Without this, a hub with 2000 backlinks would outrank a leaf node the user explicitly pointed at.

## Key implementation details

- `resolve_exact()` — exact resolution only, no partial matching (added to `Index`)
- `ContainsWord` trait — word-boundary matching for wikilink title fallback
- `truncate_to_budget()` — breaks at `\n\n` first, then `. `, then space; adds truncation marker
- `wikilink_re()` — cached via `OnceLock` to avoid recompilation per query
- Stopwords filter prevents generic single words ("about", "the") from becoming high-confidence seeds

## What not to do

- Don't let `.gitignore` affect the crawl — only exclude hidden dotfiles (`.env`, `.helix`, etc.) and build bloat directories
- Don't use substring matching for explicit wikilink queries (`[[Orb]]` should NOT match "Orbis")
- Don't skip a wikilink target just because its body exceeds the budget
