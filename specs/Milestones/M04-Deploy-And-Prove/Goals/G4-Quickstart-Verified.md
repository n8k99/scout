---
title: G4-Quickstart-Verified
type: "[[Goal]]"
status: open
milestone: "[[M04-Deploy-And-Prove]]"
created: 2026-06-20
---
# G4: README Quickstart Works on Clean Checkout

The README quickstart must work on a fresh clone.

## Deliverables

- `cargo build` succeeds on clean checkout
- `cargo test` passes on clean checkout
- Quickstart steps are accurate and minimal
- No hidden prerequisites

## Acceptance Criteria

- [ ] `cargo build` succeeds (all three crates)
- [ ] `cargo test` passes (all tests)
- [ ] Quickstart: build → init → recall → ingest all work with test corpus
- [ ] README lists Rust toolchain requirement
- [ ] README documents both local and cloud dispatch paths
