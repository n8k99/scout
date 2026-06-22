---
title: G1-ECS-Deploy
type: "[[Goal]]"
status: open
milestone: "[[M04-Deploy-And-Prove]]"
created: 2026-06-20
---
# G1: ECS Deployable Packaging

Make the reasoning service deployable on Alibaba ECS with clear build/run instructions.

## Deliverables

- Dockerfile for `scout-server`
- Docker Compose for quick local testing
- Deploy script / instructions for ECS
- Health check endpoint confirmed

## Acceptance Criteria

- [ ] `Dockerfile` builds `scout-server` from source (multi-stage build)
- [ ] Image is small (< 50MB) using `debian-slim` or `alpine`
- [ ] `docker-compose.yml` for local dev with env var config
- [ ] `deploy/ecs-deploy.sh` or documented steps for ECS deployment
- [ ] Service is confirmed reachable by public IP returning a Qwen completion
