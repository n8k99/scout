---
title: Team Decisions
---

# Team Decisions

Key decisions made by the Atlas team:

1. **Rust for the engine** — near-dependency-free, portable, fast. The [[Memory
   Engine]] and [[Dispatch Layer]] are pure Rust.
2. **Stateless cloud** — the [[Reasoning Service]] on [[Alibaba Cloud]] holds no
   state. This simplifies deployment and [[Security]].
3. **Markdown as database** — no sidecar store. The [[Crawler]] indexes whatever
   markdown the user already has.
4. **Local-first by default** — offline mode works without any cloud setup. The
   [[Dispatch Layer]] defaults to Local Dispatch.

See [[Architecture]] for the overall design and [[Product Vision]] for the mission.
