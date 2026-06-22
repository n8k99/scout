---
title: Architecture
type: "[[System]]"
---

# Architecture

The system uses a three-tier architecture with a local-first design.

The [[Memory Engine]] handles all persistent state. The [[Dispatch Layer]] routes
requests between local and remote reasoning paths. [[Security]] is enforced at
every boundary.

Key principles:
- Local-first: no persistent data leaves the device
- Stateless cloud: the reasoning service holds no memory
- Pluggable dispatch: swap between local and remote reasoning
