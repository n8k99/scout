---
title: G4-E2E-Tests
type: "[[Goal]]"
status: open
milestone: "[[M03-Qwen-Cloud-Seam]]"
created: 2026-06-20
---
# G4: End-to-End Tests + README

Prove the dispatch seam works end-to-end and document the Qwen API call location.

## Deliverables

- Integration test: start service, recall via Qwen dispatch, verify response
- Test that service is stateless (restart between calls loses nothing)
- README updated with Qwen dispatch configuration
- Clear reference to the Qwen Cloud API call file

## Acceptance Criteria

- [ ] Integration test starts service in-process, sends recall, gets completion
- [ ] Test proves local + Qwen dispatch are both selectable
- [ ] README documents `--dispatch qwen --service-url <url>` usage
- [ ] README references the file containing the Qwen Cloud API call
- [ ] End-to-end: recall → service → Qwen → answer round-trips
