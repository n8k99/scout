---
title: Dispatch Layer
---

# Dispatch Layer

The Dispatch Layer is the single point in Atlas where local memory meets remote
reasoning. Everything upstream is local; everything downstream is the cloud.

## Implementations

- **Local Dispatch** — offline stub that formats recall context into a templated
  answer. No network calls. Used for fully-offline mode.
- **Qwen Dispatch** — calls the [[Reasoning Service]] on [[Alibaba Cloud]], which
  calls Qwen Cloud. The memory stays local.

The dispatch is configurable at runtime. Users can switch between local and cloud
reasoning without restarting.

Part of the overall [[Architecture]]. The [[Memory Engine]] feeds it a ranked slice.
