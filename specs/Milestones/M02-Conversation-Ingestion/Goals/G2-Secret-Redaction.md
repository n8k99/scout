---
title: G2-Secret-Redaction
type: "[[Goal]]"
status: open
milestone: "[[M02-Conversation-Ingestion]]"
created: 2026-06-20
---
# G2: Secret Redaction + Cleaning Pass

Mandatory redaction of credentials before writing any record. A leaked credential
in output is a build failure.

## Deliverables

- `SECRET_PATTERNS` — regex list for common secret formats
- `redact(text) → redacted_text` function
- Cleaning pass: strip system bootstrap text, per-line timestamps
- Tested against seeded secrets

## Acceptance Criteria

- [ ] `redact()` strips: `sk-*`, `ghp_*`, `gho_*`, `github_pat_*`, `xoxb-*`, `xoxp-*`,
      `xoxs-*`, `Bearer <token>`, PEM private keys (`-----BEGIN ... PRIVATE KEY-----`)
- [ ] Redaction replaces with `[REDACTED]` — the original value is not recoverable
- [ ] Test feeds known secrets and asserts none appear in output
- [ ] Cleaning pass strips system prompt boilerplate and excessive timestamps
