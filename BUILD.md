# Scout — Build Brief for Qwen

This is the orientation document for the coding agent (Qwen) building Scout. Read
it first, then read [`Scout.md`](./Scout.md) (the architecture) and the work
breakdown under [`specs/`](./specs/).

## What you are building

Scout is a **local-first memory agent**. It crawls a folder of markdown, treats
the `[[wikilink]]` graph as its database, and answers questions by walking that
graph under a token budget. A frontier model (Qwen) does the reasoning; Scout does
the remembering. The user's memory stays on their machine; only the current turn's
small ranked slice is sent to the model.

Memory is not only hand-authored notes. A conversation scraper (the Ingestor) folds
past conversations into the same markdown graph — redacted at ingest — so Scout can
recall what was said in earlier chats, not just what the user wrote down.

## The rules (do not break these)

1. **No vectors, no embeddings, no vector database.** Retrieval is a bounded walk
   of the wikilink graph. `cargo tree` must contain no embedding model, no vector
   index, and no inference runtime.
2. **No sidecar database.** The markdown files are the database. The only allowed
   on-disk artifact is a rebuildable index cache plus the new dated records Scout
   writes back.
3. **Memory is local.** The corpus never leaves the user's device. The cloud
   service is stateless and stores nothing between calls.
4. **Stay portable.** Near-dependency-free pure Rust; runs anywhere.
5. **Redact secrets on ingest.** The conversation scraper must strip credentials
   (API keys, tokens, bearer tokens, passwords, private keys) before writing any
   record. A leaked credential in output is a build failure.

## How the work is organized

This repo uses a four-tier work breakdown: **Architecture → Project → Milestone →
Goal → Issue.**

- **Architecture** (done): [`Scout.md`](./Scout.md) — the binding design.
- **Project** (done): [`specs/Project.md`](./specs/Project.md) — vision + roadmap.
- **Milestones** (done): [`specs/Milestones/`](./specs/Milestones/) — the phases
  you build, each with Objective and Success Criteria.

**Your job:** for each Milestone, generate the **Goals** (concrete deliverables)
and **Issues** (atomic tasks) under
`specs/Milestones/<Milestone>/Goals/` and `.../Issues/`, then implement them. Use
the templates in `~/Templates/` (`Goal.md`, `Issue.md`) for the file shape, or copy
the frontmatter pattern from any existing Milestone file. Each Issue needs an
`## Acceptance Criteria` section with observable, testable checkboxes.

Work the Milestones in order (M01 → M02 → M03 → M04). Within a Milestone, build a Goal at
a time, commit per Issue with a clear message, and only mark an Issue done when its
acceptance criteria actually pass.

## Prerequisite (the human does this before you start)

The repo must be seeded with the source of two existing Rust crates that Scout is
carved from — `bastion-brain` (the 8-stage pipeline) and `bastion-vault` (the
wikilink crawler + index). You refactor and decouple those from their original app
config; you do not reimplement them from scratch. If those crates are not yet in
the repo when you start, stop and ask for them.

## What is NOT your job

These are the human's, not yours — don't attempt them:

- Restoring the Alibaba Cloud account / billing and provisioning the ECS instance.
- Recording the deployment-proof video and the 3-minute demo video.
- Writing the optional blog post and submitting on Devpost.

You build the software and prepare it to be deployed and demonstrated; the human
runs the cloud account and records the proofs.

## Definition of done (for the build you own)

- `scout --root <folder>` crawls markdown, builds the graph, and answers recall
  queries by graph walk — with no vector dependency in `cargo tree`.
- Write-back persistence works across sessions.
- Conversation ingestion converts exports into redacted, dated markdown the crawler
  indexes; recall reaches a fact stated only in an ingested conversation.
- A prompt-submit hook injects recall automatically (ambient recall).
- The dispatch seam has two working implementations: local/offline and
  Qwen-via-the-reasoning-service.
- The reasoning service calls Qwen Cloud and is ready to run on Alibaba ECS.
- README quickstart works on a clean checkout.
