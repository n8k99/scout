---
title: G3-Dispatch-Selection
type: "[[Goal]]"
status: open
milestone: "[[M03-Qwen-Cloud-Seam]]"
created: 2026-06-20
---
# G3: Configurable Dispatch Selection

CLI and config support for selecting between local and Qwen dispatch.

## Deliverables

- `DispatchType` enum in `ScoutConfig`: `Local` or `Qwen`
- CLI flag `--dispatch local|qwen` or env var `SCOUT_DISPATCH`
- Service URL config in `ScoutConfig`
- Default remains `Local` for offline use

## Acceptance Criteria

- [ ] `ScoutConfig` has `dispatch: DispatchType` and `service_url: Option<String>`
- [ ] CLI supports `--dispatch qwen --service-url http://localhost:8080`
- [ ] Default dispatch is `Local` (no breaking change from M01)
- [ ] `scout status` shows which dispatch is configured
