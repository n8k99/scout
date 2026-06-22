---
title: G2-Qwen-Dispatch
type: "[[Goal]]"
status: open
milestone: "[[M03-Qwen-Cloud-Seam]]"
created: 2026-06-20
---
# G2: Qwen Dispatch Implementation

Add `QwenDispatch` to scout-core — implements the `Dispatch` trait by calling the reasoning service (or Qwen Cloud directly).

## Deliverables

- `QwenDispatch` struct implementing `Dispatch` trait
- HTTP client that POSTs to the reasoning service endpoint
- Configurable: service URL, timeout, max tokens
- Fallback to local dispatch if service is unreachable

## Acceptance Criteria

- [ ] `QwenDispatch` implements `fn answer(&self, payload: &Payload, query: &str) -> String`
- [ ] Constructs the correct request body (context_text + query + params)
- [ ] Parses the response and extracts the completion text
- [ ] On service error, returns a clear error message (not a panic)
- [ ] The file containing the Qwen Cloud API call is clearly identifiable
