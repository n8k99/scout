---
name: gitignore-aware-corp-crawl
description: Scout does NOT follow .gitignore — only hidden dotfiles and build bloat are excluded
source: auto-skill
extracted_at: '2026-06-23T06:16:12.177Z'
---

# Gitignore-Aware Corpus Crawl (CORRECTED)

**Scout does NOT respect `.gitignore`.** The `WalkBuilder` is configured with `git_ignore(false)`.

## The Actual Behavior

```rust
walker
    .git_ignore(false)      // ← .gitignore is IGNORED
    .hidden(true)           // ← Only dotfiles excluded (.env, .helix, .claude, etc.)
    .require_git(false);
```

The crawler skips only:
- **Hidden dotfiles** — files/directories starting with `.` (e.g. `.env`, `.helix`, `.claude`)
- **Build bloat** — hardcoded skip list: `node_modules`, `target`, `dist`, `.git`, `.obsidian`, `.scout`, `.cache`

Everything else is crawled, regardless of `.gitignore` content. This means `Documents/`, `Pictures/`, `Public/` — even if gitignored — are fully indexed.

## Why This Was Confusing

The user's `~/.gitignore` has `Documents/` listed as ignored, but Scout **does not read it**. The confusion arose when testing with a stale index cache that was built before `git_ignore(false)` was verified. After rebuilding the cache, all files in gitignored directories appeared correctly.

## Key Principle

Scout crawls the **entire data surface** except hidden dotfiles and build tool directories. The user said: "hidden files were to be left out" — meaning dotfiles only, NOT .gitignore directives.
