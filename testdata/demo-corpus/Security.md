---
title: Security
---

# Security

Atlas's security posture: memory is local, the cloud is stateless, and secrets are
redacted at ingest.

## Rules

1. The [[Memory Engine]] never sends persistent data over the network
2. The [[Reasoning Service]] stores no corpus — restart loses nothing
3. The [[Ingestor]] strips credentials before writing any record
4. The real user vault never appears on any cloud machine

## Redaction

The Ingestor redacts: API keys (`sk-*`), GitHub tokens (`ghp_*`), Slack tokens
(`xoxb-*`), Bearer tokens, AWS keys (`AKIA*`), PEM private keys, JWTs.

See [[Ingestor]] for the full pattern list.

Part of the [[Architecture]]. Enforced at every boundary of the [[Dispatch Layer]].
