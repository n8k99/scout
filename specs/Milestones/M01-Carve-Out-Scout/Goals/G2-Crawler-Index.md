---
title: G2-Crawler-Index
type: "[[Goal]]"
status: open
milestone: "[[M01-Carve-Out-Scout]]"
created: 2026-06-20
---
# G2: Markdown Crawler + Wikilink Index

Crawl a directory of markdown, extract `[[wikilink]]` edges, build a resolution map
and backlink index. Gitignore-aware via the `ignore` crate.

## Deliverables

- File discovery (recursive, gitignore-aware)
- `[[wikilink]]` extraction from markdown body
- Resolution map: link target string → canonical file path
- Backlink index: inbound edges per node
- Optional on-disk index cache (bincode, rebuildable)

## Acceptance Criteria

- [ ] Given a directory with N markdown files containing M wikilinks, the index has
      exactly N nodes and M directed edges
- [ ] Resolving a wikilink returns the correct file path (case-insensitive match,
      handles `.md` optional extension, handles `folder/file` paths)
- [ ] `backlinks(path)` returns all nodes that link TO the given file
- [ ] Index cache round-trip: save → load produces identical index
- [ ] Rebuild from source always matches a loaded cache
