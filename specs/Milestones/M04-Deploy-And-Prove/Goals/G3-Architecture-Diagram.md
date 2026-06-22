---
title: G3-Architecture-Diagram
type: "[[Goal]]"
status: open
milestone: "[[M04-Deploy-And-Prove]]"
created: 2026-06-20
---
# G3: Architecture Diagram

Committed architecture diagram showing the full data flow.

## Deliverables

- `docs/architecture.md` with text-based diagram
- `docs/architecture.svg` or `docs/architecture.png`
- Shows: local memory + Ingestor → seam → ECS reasoning → Qwen

## Acceptance Criteria

- [ ] Diagram file committed to repo
- [ ] Shows all three units: Scout (local), Reasoning Service (ECS), Qwen Cloud
- [ ] Shows data flow: prompt → crawl/walk/rank → dispatch → Qwen → answer → write-back
- [ ] Marks which components run locally vs remotely
- [ ] Referenced from README
