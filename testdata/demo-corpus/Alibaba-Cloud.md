---
title: Alibaba Cloud
---

# Alibaba Cloud

Atlas uses Alibaba Cloud for the cloud reasoning path.

## Services Used

- **ECS** — runs the [[Reasoning Service]] (stateless HTTP server)
- **VPC** — network isolation for the service

## Configuration

The service reads its configuration from environment variables:
- `DASHSCOPE_API_KEY` — Qwen Cloud API key
- `QWEN_ENDPOINT` — API endpoint (default: DashScope URL)
- `QWEN_MODEL` — model name (default: `qwen-turbo`)

## Deployment

See [[Deployment]] for the full infrastructure setup. The [[Dispatch Layer]]
connects to this service when Qwen dispatch is enabled.
