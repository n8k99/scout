---
title: G03-Integration-Tests-And-Docs
type: "[[Goal]]"
parent_milestone: "[[M06-Harness-Plugin]]"
project: "[[Scout]]"
status: open
assigned: "Qwen"
---
# G03: Integration Tests & Documentation

Verify both integration paths work end-to-end and document how to use them.

## Acceptance Criteria

- [ ] Integration test: library `RecallHandle::recall()` output matches
      `scout recall --format json` output for same query + root
- [ ] Integration test: writeback creates valid dated markdown that subsequent
      recall can reach
- [ ] README section: "Harness Integration" with library + CLI examples
- [ ] README section: "Hook Pattern" showing how a prompt-submit hook works
- [ ] `cargo test` passes with new tests included

## Issues

- I10: Write library-vs-CLI parity test
- I11: Write writeback-then-recall round-trip test
- I12: Add harness integration docs to README
