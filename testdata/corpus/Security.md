---
title: Security
---

# Security

Security in the system centers on keeping memory local and redacting secrets.

The [[Memory Engine]] never sends persistent data over the network. The [[Ingestor]]
strips credentials before writing any record.

Key rules:
- API keys, tokens, and private keys are redacted at ingest time
- The reasoning service is stateless — it holds no corpus
- The user's vault never appears on any cloud machine

See [[Architecture]] for the threat model.
