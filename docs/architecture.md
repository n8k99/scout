---
title: Scout Architecture
type: "[[Architecture]]"
status: documented
created: 2026-06-20
---

# Scout Architecture

## Overview

Scout is a local-first memory agent. Point it at a folder of markdown and it
becomes a memory system that remembers across sessions — without uploading your
notes anywhere.

## Data Flow

```
┌─────────────────────────────────────────────────────────────┐
│                    LOCAL MACHINE                            │
│                                                             │
│  ┌──────────┐    ┌─────────────────────────────────────┐   │
│  │  User     │    │         Scout (scout-core)          │   │
│  │  Prompt   │───▶│                                     │   │
│  └──────────┘    │  ① Crawler                          │   │
│                  │     └─ crawl markdown root           │   │
│                  │     └─ build wikilink graph           │   │
│                  │     └─ resolution map + backlinks     │   │
│                  │                                      │   │
│                  │  ② Recall Pipeline                   │   │
│                  │     └─ parser → walker → cascade     │   │
│                  │     └─ ranker → assembler → Payload  │   │
│                  │                                      │   │
│                  │  ④ Ingestor                          │   │
│                  │     └─ parse transcripts (JSONL/JSON) │   │
│                  │     └─ clean + redact secrets         │   │
│                  │     └─ write dated markdown records   │   │
│                  │                                      │   │
│                  │  ⑤ Write-Back                        │   │
│                  │     └─ append exchange as new note    │   │
│                  │     └─ cross-session persistence      │   │
│                  └──────────────────┬──────────────────┘   │
│                                     │                      │
│                          ┌──────────▼──────────┐           │
│                          │   ③ Dispatch Seam    │           │
│                          │                     │           │
│                          │  ┌───────────────┐  │           │
│                          │  │ Local Dispatch│  │           │
│                          │  │ (offline)     │  │           │
│                          │  └───────────────┘  │           │
│                          │         OR          │           │
│                          │  ┌───────────────┐  │           │
│                          │  │ Qwen Dispatch │──┼───────┐   │
│                          │  │ (HTTP POST)   │  │       │   │
│                          │  └───────────────┘  │       │   │
│                          └─────────────────────┘       │   │
└────────────────────────────────────────────────────────┼───┘
                                                         │
┌────────────────────────────────────────────────────────┼───┐
│                    ALIBABA ECS                         │   │
│                                                        │   │
│  ┌──────────────────────────────────────┐              │   │
│  │  ⑥ Reasoning Service (scout-server)  │              │   │
│  │                                      │              │   │
│  │  POST /complete                      │              │   │
│  │  → receive Payload (context + query) │              │   │
│  │  → call Qwen Cloud API               │              │   │
│  │  → return Completion                 │              │   │
│  │                                      │              │   │
│  │  STATELESS: no corpus, no memory     │              │   │
│  └──────────────────┬───────────────────┘              │   │
│                     │                                   │   │
└─────────────────────┼───────────────────────────────────┼───┘
                      │                                   │
┌─────────────────────┼───────────────────────────────────┼───┐
│                    QWEN CLOUD                           │   │
│                                                         │   │
│  ┌───────────────────▼──────────────────────────────┐   │   │
│  │  DashScope API                                   │   │   │
│  │  → receive system + user prompt                  │   │   │
│  │  → generate completion                           │   │   │
│  │  → return answer                                 │   │   │
│  └──────────────────────────────────────────────────┘   │   │
│                                                         │   │
│  STATELESS: sees only current turn's ranked slice       │   │
└─────────────────────────────────────────────────────────┼───┘
                                                          │
                                                          ▼
┌─────────────────────────────────────────────────────────────┐
│  Reply → displayed to user → write-back appends to notes    │
└─────────────────────────────────────────────────────────────┘
```

## Components

| # | Component | Location | Description |
|---|-----------|----------|-------------|
| ① | Crawler | Local | Crawls markdown, builds wikilink graph |
| ② | Recall Pipeline | Local | Parser → Walker → Cascade → Ranker → Assembler |
| ③ | Dispatch Seam | Local | Pluggable: Local or Qwen dispatch |
| ④ | Ingestor | Local | Parses transcripts, redacts secrets, writes markdown |
| ⑤ | Write-Back | Local | Appends exchange records for cross-session memory |
| ⑥ | Reasoning Service | Alibaba ECS | Stateless HTTP server calling Qwen Cloud |

## Security Posture

- **Memory is local** — the corpus never leaves the user's device
- **Cloud is stateless** — the reasoning service holds no corpus between calls
- **Secrets are redacted** — the Ingestor strips credentials at ingest time
- **No vectors** — `cargo tree` contains zero ML/embedding dependencies
- **No sidecar DB** — the markdown files *are* the database

## Key Files

- **Qwen Cloud API call:** `crates/scout-server/src/main.rs` → `call_qwen_cloud()`
- **Secret patterns:** `crates/scout-core/src/ingest/redact.rs` → `SECRET_PATTERNS`
- **Dispatch trait:** `crates/scout-core/src/dispatch.rs` → `trait Dispatch`
