---
title: Architecture
---

# Atlas Architecture

Atlas uses a three-tier design:

1. **Local Memory** — the [[Memory Engine]] runs on the user's machine, crawling
   their markdown and building a wikilink graph.
2. **Dispatch Seam** — the [[Dispatch Layer]] is the single point where local
   memory meets remote reasoning. It's pluggable.
3. **Cloud Reasoning** — the [[Reasoning Service]] runs on [[Alibaba Cloud]] and
   calls Qwen Cloud for the current turn's reasoning.

The user's memory never leaves their device. Only the current turn's small ranked
slice crosses the wire to Qwen.

See [[Security]] for the threat model and [[Deployment]] for the infrastructure.
