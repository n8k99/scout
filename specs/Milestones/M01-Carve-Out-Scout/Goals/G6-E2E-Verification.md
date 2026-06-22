---
title: G6-E2E-Verification
type: "[[Goal]]"
status: open
milestone: "[[M01-Carve-Out-Scout]]"
created: 2026-06-20
---
# G6: End-to-End Verification

Integration tests and assertions that prove M01's success criteria hold.

## Deliverables

- Synthetic test corpus (5-10 interconnected markdown files)
- Integration tests: crawl → recall → write-back → recall-again
- Token budget observable test
- `cargo tree` dependency audit in CI or test

## Acceptance Criteria

- [ ] Integration test passes: seed corpus → crawl → recall finds correct node
- [ ] Integration test passes: recall → write-back → new session recalls written fact
- [ ] Token budget test: payload size is bounded at configured limit
- [ ] `cargo tree` audit: zero vector/embedding/inference-runtime crates confirmed
- [ ] README quickstart (`scout --root <folder>`) works on a clean checkout
