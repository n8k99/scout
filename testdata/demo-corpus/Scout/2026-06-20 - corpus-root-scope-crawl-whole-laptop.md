---
date: 2026-06-20T13:57:17.315190888-04:00
type: "[[Recall]]"
query: "corpus root scope crawl whole laptop"
query_hash: 62c04cb8e76918ba9a1077f4504e242552a22267cacef2bb71c2e9678a00ade7
---

# corpus root scope crawl whole laptop

Tags: [[Ingestor]] [[Why-No-Vectors]]

## Question

corpus root scope crawl whole laptop

## Answer

Based on 2 relevant note(s):

**From Ingestor** (relevance: 100%):

# Ingestor

The Ingestor converts past conversations into memory. It parses transcript exports
(JSONL, JSON array), cleans boilerplate, redacts secrets, and writes dated markdown
records into the memory root.

## Input Formats

- **JSONL** — line-delimited JSON: `{"role": "user", "content": "..."}`
- **JSON Array** — `[{ "role": "...", "content": "..." }]`

## Pipeline

1. Parse transcript
2. Strip system bootstrap messages
3. **Redact secrets** (see [[Security]])
4. Derive title from first...

**From Why No Vectors** (relevance: 100%):

# Why No Vectors

Atlas deliberately avoids vector embeddings and vector databases. Here's why:

## The Problem with Vectors

Most memory agents embed your entire corpus and upload it to a cloud vector database.
Your memory lives in someone else's datacenter. Vector search also requires an
embedding model (extra dependency, extra runtime) and produces fuzzy results that
don't respect the author's intentional link structure.

## Our Approach

Atlas treats the `[[wikilink]]` graph *as* the databa...


