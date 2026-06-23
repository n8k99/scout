---
name: hidden-files-only-exclusion
description: Scout crawler must exclude hidden dotfiles only — never follow .gitignore rules
source: auto-skill
extracted_at: '2026-06-23T06:16:12.177Z'
---

# Hidden-Files-Only Exclusion

Scout's corpus crawler must exclude **hidden filesystem entries only** (files/directories starting with `.`), NOT respect `.gitignore` directives.

## The Rule

The user explicitly stated: "hidden files were to be left out of the index" — meaning dotfiles like `.claude`, `.env`, `.helix`, etc. This does NOT mean following `.gitignore`.

## What to Exclude

Only skip these at the filesystem level:
- Files/directories starting with `.` (hidden entries)
- Build/tool bloat: `node_modules`, `target`, `.git`, `.obsidian`, `.scout`, `.cache`

## What NOT to Do

- Do NOT set `git_ignore(true)` on the walker
- Do NOT read `.gitignore` files for exclusion rules
- Do NOT skip directories just because they're listed in a `.gitignore`

## Implementation

In `crawl.rs`, the `WalkBuilder` must have:

```rust
walker
    .git_ignore(false)      // ← NEVER true — user data lives in gitignored dirs
    .hidden(true)           // ← exclude dotfiles
    .require_git(false);
```

## Why This Matters

Users commonly have `.gitignore` with `/*` + selective un-ignores (e.g., the entire `Documents/` directory is gitignored). Following `.gitignore` silently excludes massive portions of the user's data surface — the opposite of what a local-first memory agent should do.
