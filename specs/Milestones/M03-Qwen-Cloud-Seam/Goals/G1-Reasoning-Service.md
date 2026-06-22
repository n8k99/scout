---
title: G1-Reasoning-Service
type: "[[Goal]]"
status: open
milestone: "[[M03-Qwen-Cloud-Seam]]"
created: 2026-06-20
---
# G1: Stateless Reasoning Service (HTTP)

A small HTTP service that receives an assembled payload, calls Qwen Cloud, and returns the completion. Stateless — no corpus, no memory between calls.

## Deliverables

- HTTP server with single `/complete` endpoint
- Accepts JSON payload (context text + query + model params)
- Calls Qwen Cloud API, returns completion text
- Configurable via env vars (API key, endpoint, model name)

## Acceptance Criteria

- [ ] `POST /complete` accepts `{ "context": "...", "query": "...", "max_tokens": 1024 }`
- [ ] Returns `{ "completion": "..." }` on success
- [ ] Returns `{ "error": "..." }` with 400/500 on failure
- [ ] Service stores no corpus or memory — restart loses nothing
- [ ] Service runs as standalone binary: `scout-server --port 8080`
