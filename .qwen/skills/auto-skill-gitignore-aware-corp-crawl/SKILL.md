---
name: gitignore-aware-corp-crawl
description: Scout respects .gitignore by default — user's ~/.gitignore with /* + selective un-ignores excludes Documents/ from ~ corpus crawl
source: auto-skill
extracted_at: '2026-06-22T23:04:25.635Z'
---

# Gitignore-Aware Corpus Crawl

Scout uses the `ignore` crate to respect `.gitignore` during filesystem crawls (Law 2: no sidecar DB). This means Scout only indexes files that `git` would consider unignored.

## The Gotcha

User's `~/.gitignore` has this pattern:

```
# Ignore everything by default
/*

# Un-ignore GOTCHA framework
!.gitignore
!CLAUDE.md
!goals/
!tools/
!memory/
...

# Explicitly ignored user directories
Documents/
Pictures/
Videos/
Music/
Public/
```

When `scout init --root ~` or the hook runs with `SCOUT_ROOT=~`, **Documents/ is excluded** from the index. Files like `~/Documents/D&D/chronicles/realms/Factions/Major Arcana/The World.md` won't appear in recall results.

## How to Fix

### Option 1: Gitignore override (recommended)
Add to `~/.gitignore` under a Scout section:

```
# Scout corpus — crawl these directories regardless of git status
!Documents/
!Pictures/
```

### Option 2: Multiple corpus roots
Set `SCOUT_ROOT` to include specific directories:

```bash
export SCOUT_ROOT=~/Documents/D\&D
```

Or build separate indices for different roots.

### Option 3: No-gitignore flag (future)
If Scout gains a `--no-gitignore` flag or `SCOUT_IGNORE_GITIGNORE=1` env var, it would crawl everything regardless of gitignore rules.

## Key Principle
Scout's gitignore respect is **by design** — it's a feature, not a bug. The crawl is deterministic and transparent. If a file isn't in the index, check gitignore first.
