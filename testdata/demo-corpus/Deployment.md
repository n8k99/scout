---
title: Deployment
---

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

Atlas works fully offline with no cloud dependency. Just `scout --root ~/notes`.
The [[Dispatch Layer]] uses Local Dispatch — no network calls.

See [[Architecture]] for the overall design and [[Security]] for deployment security.
