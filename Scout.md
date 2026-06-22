---
type: "[[Architecture]]"
name: "Scout"
status: spec
created: 2026-06-20
target: "Qwen Cloud Global AI Hackathon 2026 — Track 1: MemoryAgent"
deadline: 2026-07-09T14:00:00-07:00
license: MIT
implementer: "Qwen (the hackathon's own coding agent)"
spec_author: "Claudian (architecture only)"
---

# Scout — Architecture

> Point it at any folder of markdown and it becomes a local memory agent.
> The memory stays on your machine. Only the current turn's reasoning is rented from the cloud.

Scout is a **weightless, local-first memory agent**. It crawls a directory of
markdown, treats the hand-authored `[[wikilink]]` graph *as* its database, and
answers questions by walking that graph under a token budget — **no embeddings,
no vector store, no sidecar database, no model weights of its own**. The frontier
model (here, Qwen) does the reasoning; Scout does the remembering.

This document is the **architecture spec only**. The implementation is performed
by Qwen, the hackathon's own coding agent, from this contract.

## Thesis

Every other memory agent in this category embeds the user's entire corpus and
**uploads all of it into a cloud vector database**. The memory lives in the
datacenter. Scout inverts this:

- **Memory is local.** The graph and the retrieval pipeline run on the user's own
  device. Nothing persistent ever leaves it. No embeddings uploaded, no corpus in
  the cloud, no vector index to breach.
- **Only reasoning is remote.** For the current turn, Scout assembles a minimal,
  ranked, token-budgeted slice and sends *only that* to Qwen Cloud. The cloud is
  stateless — it sees one turn's working set, never the archive.

The per-turn slice already crosses the wire to *some* frontier model in any
hosted-LLM setup; Scout changes nothing about that posture. What it refuses to do
is ship your whole memory to a server.

## Laws (non-negotiable constraints)

These are inherited from the engine Scout is carved out of and must hold:

1. **No vectors.** Retrieval is a bounded walk of the wikilink graph. No embedding
   model, no vector DB, no ANN index. `cargo tree` must contain no inference
   runtime and no model weights.
2. **No sidecar database.** The markdown files *are* the database. The only
   persisted artifact is an optional on-disk index cache (rebuildable from the
   files at any time) and the new dated records Scout writes back.
3. **Local-first.** The corpus never leaves the device. The cloud service is
   stateless and holds no memory between calls.
4. **Portable / weightless.** The engine is near-dependency-free pure Rust and
   runs anywhere, including entirely on a cloud VM if a user chooses.
5. **Secrets never persist.** Conversation ingestion redacts credentials (API
   keys, tokens, bearer tokens, passwords, private keys) before writing any record.
   A leaked credential in ingested output is a build failure, not a warning.

## Components

Three units, each with one job.

### ① Scout — the local memory binary (the edge client)

Carved out of the existing `bastion-brain` + `bastion-vault` crates into one
standalone, **root-agnostic** binary. This is the bulk of the product and it runs
entirely on the user's machine.

Responsibilities:

- **Crawl + index.** On first run, crawl a user-chosen markdown root
  (`--root`, default `$HOME` or a notes folder), build the resolution map and
  backlink index. Reuses `bastion-vault::VaultIndex::build(root, patterns)` and
  `walk_vault` — gitignore-aware via the `ignore` crate.
- **Watch + re-index.** On file change, incrementally update the index
  (`VaultIndex::update` / `index_file` / `deindex_file` already exist).
- **Recall.** Run pipeline stages 1–6: `parser → walker → cascade → ranker →
  assembler`, producing a token-budgeted `Payload` (ranked slice + persona). The
  walker reaches the index through `bastion-brain`'s existing `Authority` seam.
- **Write-back (persistence).** Stage 8: append the exchange as a dated, linked
  record into the memory root, so the next session remembers this turn. **This is
  the track's "persistent memory that accumulates experience" — and it stays 100%
  local.**

What it must NOT assume: any pre-existing Bastion vault, Bastion's settings
directory, or any Bastion app config. Scout is self-contained. Ignore patterns
come from a Scout config or sensible defaults, not `read_ignore_patterns` against
a Bastion settings dir.

### ④ The Ingestor — conversation scraper (local, offline pre-step)

A local, offline tool that turns **past conversations** into memory. It converts
conversation transcript exports — agent JSON/JSONL, common chat exports (e.g. a
ChatGPT export) — into dated, wikilinked markdown records in the memory root, in
the exact format the crawler (①) already indexes. There is no separate conversation
store; conversations become ordinary nodes in the same graph.

Responsibilities:

- **Parse** transcripts from one or more export formats into per-conversation
  records.
- **Clean** boilerplate (system bootstraps, per-line timestamps) so the record
  reads as the conversation.
- **Redact** secrets before writing anything (Law 5). The reference pattern set is
  the existing `agent_json_to_nexus.py` `SECRET_PATTERNS` (api keys, `Bearer`,
  `sk-`, `gh*_`, `xox*-`, PEM private keys).
- **Emit** a dated `YYYY-MM-DD - <title>.md` note with `[[wikilinks]]`; idempotent
  over a time window (re-running does not duplicate).

It runs offline and writes only to the local memory root — no transcript content
leaves the device during ingest. Once written, these records are recalled by exactly
the same graph walk as any other note.

### ② Reasoning service — stateless backend on Alibaba ECS

A small HTTP service. One job: receive a `Payload`, call **Qwen Cloud**, return
the `Completion`.

- Holds no memory, no corpus, no state between calls. Restart loses nothing.
- This is the artifact that satisfies "a backend running on Alibaba Cloud" and
  "code showing use of Qwen Cloud / Alibaba Cloud APIs."
- Depends on the Qwen Cloud model API only.

### ③ The Qwen dispatch seam

`bastion-brain` pipeline stage 7 ("skill dispatch") today shells out to a frontier
CLI. Scout adds a **second implementation** of that seam: instead of a local CLI,
POST the assembled `Payload` to unit ② and read back the `Completion`.

This is the single point where edge meets cloud. Everything upstream is local;
everything in the cloud is downstream of this one call. The seam is pluggable: a
fully-offline Scout (local CLI) and a cloud Scout (Qwen via ECS) differ only here.

## Ambient recall — the integration that makes it work

Scout's recall is **not** a tool the user invokes. It is **ambient**: a
prompt-submit hook runs Scout's pipeline on *every* prompt and injects the ranked
slice into the context *before the frontier model sees the message*. The user just
talks; the relevant past surfaces on its own.

This is already running in production. In the environment this spec was authored
in, every user turn carries an injected block of *candidate memories* recalled by
the underlying engine over the whole local graph — that block **is** `bastion-brain`
output, produced by exactly the pipeline Scout packages. The integration is
therefore not speculative; Scout's job is to make this hook portable to any user's
markdown.

Integration shape:

- A **prompt-submit hook** (harness-level: a Claude Code / editor / shell hook, or
  a library callback) calls `scout recall "<prompt>"` and prepends the returned
  slice to the outgoing context.
- The hook is cheap and synchronous — a bounded graph walk, no network, no model.
- After the model answers, the **write-back** hook records the exchange so the next
  prompt's recall can reach it.

For the demo, this is the strongest single beat: show the agent surfacing the right
prior note **without being asked**, purely because the user mentioned a related
topic.

## Data flow (one turn)

```text
prompt
  └─▶ ① local: parser ─▶ walker ┐
                        cascade ─┴▶ ranker ─▶ assembler ─▶ Payload
                                                              │
                                                          ③ seam (HTTPS)
                                                              │
                                          ② ECS: call Qwen Cloud ─▶ Completion
                                                              │
                                          ① local: write-back to memory root
                                                              │
                                                            reply
```

The only bytes that cross the wire are the per-turn ranked slice (→ Qwen) and the
completion (← Qwen). Identical in shape to any hosted-LLM flow.

## Crawl & index detail

- Root selection: `--root <path>`; default to a configured notes folder, else
  `$HOME`. Honor `.gitignore` and a Scout ignore list.
- Link extraction: `extract_links(text)` parses `[[wikilink]]` targets.
- Resolution: `resolve` / `resolve_body` / `resolve_field` map a link target to a
  file / body / frontmatter field.
- Backlinks: `backlinks(path)` gives the inbound edges that make the walk
  bidirectional.
- Index cache: optional `VaultIndex::load(path)` / save (bincode) for fast
  startup; always rebuildable from the markdown.

## Memory sources

Scout's memory is the union of three kinds of markdown node, all in the same graph,
all indexed by the same crawler and reached by the same walk:

1. **Hand-authored notes** — whatever the user already keeps (Obsidian, Logseq,
   plain markdown).
2. **Write-back records** — the dated, linked record Scout appends after each
   exchange (§Persistence).
3. **Ingested conversations** — past chats converted by the Ingestor (unit ④),
   redacted at ingest.

There is no privileged store and no per-source special-casing: a recall walk treats
a hand-authored note, a prior answer, and a scraped conversation identically.

## Persistence & forgetting

- **Accumulation:** write-back appends a dated, wikilinked record per exchange.
  Future recalls can walk into these, so the agent's "experience" compounds.
- **Recall under limited context:** the ranker enforces a `TokenBudget` — only the
  highest-signal slice is assembled, satisfying "recall within limited context
  windows."
- **Timely forgetting:** the cascade/tier scoping plus rank decay deprioritize
  stale material so old records fall out of the working set without being deleted —
  graceful forgetting, not destruction. (Track criterion: "timely forgetting of
  outdated information.")

## Deployment

- **Local:** `scout --root <folder>` — single binary, no services required for the
  offline path.
- **Cloud (hackathon path):** unit ② deployed on one Alibaba **ECS** instance with
  a public IP; Scout's dispatch seam points at it; the seam calls Qwen Cloud.
- **Portability demo:** because the engine is weightless, the *entire* Scout
  (engine + a synthetic corpus) can also run on an ECS box to demonstrate "it runs
  anywhere, even fully on your cloud." Any corpus shown on a cloud box is
  synthetic; the real user vault never appears in any frame.

## Hackathon mapping (Track 1: MemoryAgent)

| Requirement | Satisfied by |
| --- | --- |
| Persistent memory accumulating experience | Write-back into the local memory root (§Persistence) |
| Memory from past conversations | The Ingestor converts redacted conversation exports into graph nodes (§Components ④) |
| Recall across multi-turn / cross-session | Re-crawl + walk into prior dated records |
| Recall within limited context windows | Ranker `TokenBudget` |
| Timely forgetting of outdated info | Cascade/tier scoping + rank decay |
| Qwen Cloud model usage | Unit ② calls Qwen Cloud |
| Backend deployed on Alibaba Cloud | Unit ② on ECS |
| Public open-source repo + license | This repo, MIT |
| Architecture diagram | §Data flow + §Components |
| Ambient, no-ask recall | Prompt-submit hook injects the ranked slice every turn (§Ambient recall) |
| ~3-min demo video | Build-graph → **ambient recall surfaces the right note unasked** → reopen-and-it-remembers |

Judging weights to lean into: Technical Depth (30%) — sophisticated graph-walk
retrieval with no vectors; Innovation (30%) — the local-first inversion of the RAG
norm; Impact (25%) — works on anyone's markdown (Obsidian, Logseq, plain notes),
privacy-preserving by construction.

## Build plan (for the implementer)

Phases front-load the parts outside our control and the new seams. The
authoritative, decomposed breakdown lives in `specs/` as the Project + Milestones
(M01 carve-out, M02 conversation ingestion, M03 Qwen seam, M04 deploy + prove);
the phases below are the narrative view.

- **Phase 0 — De-risk the cloud (days 1–2).** Restore Alibaba account/billing
  (free quota already exhausted), spin up a throwaway ECS instance, make one
  successful Qwen Cloud API call from it. Gate: if Qwen access is blocked, stop.
  *(Status 2026-06-22: billing restoration CLAIMED but UNVERIFIED — `~/Mail` shows
  no payment/recharge confirmation; latest Alibaba mail is "Free Quota Used Up",
  2026-06-20. Confirm in the Alibaba Console billing page before trusting access.)*
- **Phase 1 — Carve out Scout (days 2–5).** New MIT repo. Extract `bastion-brain`
  + `bastion-vault` into a standalone binary with `--root`, decoupled from Bastion
  settings. Gate: `scout --root ./notes` crawls, builds the graph, answers a
  recall query via the existing local/offline dispatch.
- **Phase 2 — The Qwen seam (days 5–8).** Add the second dispatch implementation
  (POST `Payload` → reasoning service). Build unit ②. Gate: local → ECS → Qwen →
  answer round-trips.
- **Phase 3 — Deploy + harden (days 8–11).** Unit ② live on ECS, stable,
  restartable. Author the synthetic-persona demo corpus. Gate: full arc on the
  deployed box.
- **Phase 4 — Proof + polish (days 11–16).** Architecture diagram; ECS deployment
  recording; 3-min demo video; README + text description.
- **Phase 5 — Blog + submit (days 16–19).** Optional blog post (separate prize
  pool). Submit on Devpost **a day early**.

## Risks

1. **Alibaba billing/access** — existential; Phase 0 kills it early.
2. **Qwen API shape** — token limits, auth, streaming vs. the Anthropic path;
   contained to the dispatch seam.
3. **Carve-out dependency drag** — low; `bastion-brain`/`bastion-vault` are nearly
   dependency-free, but watch the `Authority`-seam wiring that currently reaches
   into the app.

## Open decisions

- Reasoning-service language: reuse Rust, or a thin Go/Python service on ECS?
  (Default: smallest thing that authenticates to Qwen Cloud cleanly.)
- Index cache on by default, or rebuild-every-run for the demo's "watch it build"
  moment? (Default: rebuild for the video, cache for real use.)
- Synthetic corpus source: hand-authored, or generated by `bastion-hoard-seed`?

## Acceptance criteria

- [ ] `scout --root <folder>` crawls a markdown tree and builds the wikilink graph
      with no vector/embedding dependency in `cargo tree`.
- [ ] A recall query returns an answer grounded in the correct file(s) reached by
      graph walk, not by string/embedding search.
- [ ] Write-back appends a dated, wikilinked record; a subsequent session recalls
      information introduced only in a prior session.
- [ ] The ranker respects a configurable token budget (assembled payload size is
      bounded and observable).
- [ ] The dispatch seam has two working implementations: local/offline and
      Qwen-via-ECS.
- [ ] Unit ② runs on an Alibaba ECS instance, reachable by public IP, and returns
      a Qwen-generated completion.
- [ ] The real user vault never appears in any artifact recorded on a cloud box.
- [ ] Repo carries an MIT license and a README with a one-command quickstart.
- [ ] A prompt-submit hook injects Scout's recall slice automatically (ambient
      recall), demonstrated without an explicit "search memory" command.
- [ ] The Ingestor converts a conversation export into dated, wikilinked markdown
      that the crawler indexes; a recall reaches a fact stated only in an ingested
      conversation.
- [ ] Ingestion redacts known secret patterns before writing — verified by a test
      that asserts no seeded credential appears in output.
