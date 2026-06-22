---
date: 2026-06-20T13:52:14.628889913-04:00
type: "[[Recall]]"
query: "why did the team choose Alibaba Cloud"
query_hash: 41b983791b89ff73c7a075eb7f3cf3a6b14c103ca800a1cbf46abaa498b364f1
---

# why did the team choose Alibaba Cloud

Tags: [[Team-Decisions]] [[Alibaba-Cloud]] [[Deployment]]

## Question

why did the team choose Alibaba Cloud

## Answer

Based on 3 relevant note(s):

**From Team Decisions** (relevance: 100%):

# Team Decisions

Key decisions made by the Atlas team:

1. **Rust for the engine** — near-dependency-free, portable, fast. The [[Memory
   Engine]] and [[Dispatch Layer]] are pure Rust.
2. **Stateless cloud** — the [[Reasoning Service]] on [[Alibaba Cloud]] holds no
   state. This simplifies deployment and [[Security]].
3. **Markdown as database** — no sidecar store. The [[Crawler]] indexes whatever
   markdown the user already has.
4. **Local-first by default** — offline mode works wi...

**From Alibaba Cloud** (relevance: 100%):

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

See [[Deployment]] for the full i...

**From Deployment** (relevance: 50%):

# Deployment

Atlas deploys on [[Alibaba Cloud]] using ECS for the [[Reasoning Service]].

## Infrastructure

- **ECS instance** — runs the stateless reasoning service
- **Public IP** — reachable by the Scout CLI
- **Security group** — port 8080 open for the `/complete` endpoint

## Docker

The service is containerized (multi-stage Dockerfile, < 100MB image). See
`docker-compose.yml` for local testing.

## Local Mode

Atlas works fully offline with no cloud dependency. Just `scout --root ...


