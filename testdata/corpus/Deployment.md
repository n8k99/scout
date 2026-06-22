---
title: Deployment
---

# Deployment

The system deploys on [[Alibaba Cloud]] using an ECS instance for the reasoning service.

Deployment targets:
- Local: single binary, no services needed
- Cloud: reasoning service on ECS, memory stays local

The [[Dispatch Layer]] connects the local memory to the remote reasoning service.
See [[Architecture]] for the overall design.
