# Crawler

The Crawler discovers markdown files and extracts [[wikilink]] edges.

Features:
- Recursive directory walk
- Gitignore-aware via the `ignore` crate
- `[[wikilink]]` extraction from body text
- Frontmatter parsing for titles

The Crawler is a component of the [[Memory Engine]]. Its output feeds the
[[Recall Pipeline]].
