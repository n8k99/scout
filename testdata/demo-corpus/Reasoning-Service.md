---
title: Reasoning Service
---

# Reasoning Service

The Reasoning Service is a small HTTP service that receives an assembled payload,
calls Qwen Cloud, and returns the completion. It is stateless — it holds no corpus,
no memory, no state between calls. Restarting it loses nothing.

## Deployment

Runs on [[Alibaba Cloud]] ECS. Accepts `POST /complete` with `{context, query}`,
returns `{completion}`.

## Security

The service is stateless by design. It receives only the current turn's ranked slice
— never the full corpus. The [[Security]] policy ensures no user vault data persists
on the server.

Connected to the [[Dispatch Layer]]. Called by [[Qwen Dispatch]].
