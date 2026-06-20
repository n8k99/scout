# Scout

**Point it at any folder of markdown and it becomes a local memory agent.**

Scout crawls a directory of markdown, treats the hand-authored `[[wikilink]]`
graph *as* its database, and answers questions by walking that graph under a
token budget. **No embeddings. No vector store. No sidecar database. No model
weights of its own.** A frontier model does the reasoning; Scout does the
remembering.

## Why Scout is different

Most "memory agents" embed your entire corpus and upload all of it into a cloud
vector database — your memory lives in someone else's datacenter. Scout inverts
that:

- **Your memory stays on your machine.** The graph and the retrieval pipeline run
  locally. Nothing persistent ever leaves your device.
- **Only the current turn's reasoning is rented from the cloud.** Scout assembles
  a minimal, ranked, token-budgeted slice and sends *only that* to the model. The
  cloud is stateless — it never sees your archive.

It works on whatever markdown you already have — Obsidian, Logseq, or plain notes.

## Quickstart

```sh
scout --root ~/notes
```

Scout crawls `~/notes`, builds the wikilink graph, and is ready to answer. Ask it
something that spans several notes and watch it walk the graph to the right
material — then close the session, reopen, and it remembers what you told it.

## How it works

```text
prompt → [local: parse → walk → rank → assemble] → ranked slice
       → [stateless cloud: reason] → answer
       → [local: write the exchange back into your notes]
```

Three units:

1. **Scout** — the local memory binary (crawl, index, walk, rank, write-back).
2. **A stateless reasoning service** — receives one turn's slice, calls the model,
   returns the answer. Holds no memory.
3. **A dispatch seam** — the single point where local memory meets remote
   reasoning. Swap it for a fully-offline local model and Scout never touches a
   network.

See [`Scout.md`](./Scout.md) for the full architecture.

## Provenance

Scout is carved out of the `bastion-brain` + `bastion-vault` engine — a weightless,
graph-walk grounding system. The architecture was specified by one model;
the implementation was built by **Qwen** for the Qwen Cloud Global AI Hackathon
2026 (Track 1: MemoryAgent).

## License

MIT — see [`LICENSE`](./LICENSE).
