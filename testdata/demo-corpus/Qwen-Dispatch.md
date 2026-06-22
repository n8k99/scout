---
title: Qwen Dispatch
---

# Qwen Dispatch

Qwen Dispatch is the cloud reasoning implementation in the [[Dispatch Layer]].

## How It Works

1. The [[Memory Engine]] produces a ranked slice (Payload)
2. QwenDispatch POSTs the payload to the [[Reasoning Service]]
3. The service calls Qwen Cloud via the DashScope API
4. The completion is returned to the user

## Configuration

- `--dispatch qwen --service-url http://<ecs-ip>:8080`
- Or env var: `SCOUT_SERVICE_URL=http://<ecs-ip>:8080`

## Fallback

If the service is unreachable, QwenDispatch returns a clear error message. The user
can fall back to `--dispatch local` for offline mode.

See [[Dispatch Layer]] for the full dispatch picture and [[Alibaba Cloud]] for
infrastructure details.
