---
title: G5-E2E-Arc
type: "[[Goal]]"
status: open
milestone: "[[M04-Deploy-And-Prove]]"
created: 2026-06-20
---
# G5: End-to-End Arc (full pipeline)

Verify the full arc runs: crawl + ingest → ambient recall → answer → write-back → recall again.

## Deliverables

- Integration test or script that exercises the full arc
- Uses synthetic corpus (not real user data)
- Works with both local and Qwen dispatch (when API key available)

## Acceptance Criteria

- [ ] Script or test: `cargo run init` → `cargo run ingest` → `cargo run recall` → write-back → `cargo run recall` again
- [ ] Second recall reaches information from the first session's write-back
- [ ] Ingested conversation facts are recallable
- [ ] Token budget is enforced throughout
- [ ] The real user vault never appears in any artifact
