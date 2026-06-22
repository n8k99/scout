# Scout

**Point it at any folder of markdown and it becomes a local memory agent.**

Scout crawls a directory of markdown, treats the hand-authored `[[wikilink]]`
graph *as* its database, and answers questions by walking that graph under a
token budget. **No embeddings. No vector store. No sidecar database. No model
weights of its own.** A frontier model does the reasoning; Scout does the remembering.

## Why Scout is different

Most "memory agents" embed your entire corpus and upload all of it into a cloud
vector database — your memory lives in someone else's datacenter. Scout inverts that:

- **Your memory stays on your machine.** The graph and the retrieval pipeline run
  locally. Nothing persistent ever leaves your device.
- **Only the current turn's reasoning is rented from the cloud.** Scout assembles
  a minimal, ranked, token-budgeted slice and sends *only that* to the model. The
  cloud is stateless — it never sees your archive.

It works on whatever markdown you already have — Obsidian, Logseq, or plain notes.

## Prerequisites

- Rust 1.83+ (install via [rustup](https://rustup.rs/))

## Quickstart

```sh
# Build (all three crates)
cargo build --release

# Point it at a folder of markdown
cargo run -p scout-cli -- init --root ~/notes

# Watch for changes (keeps index up to date in real time)
cargo run -p scout-cli -- watch --root ~/notes

# Ask it something
cargo run -p scout-cli -- recall "what did I learn about deployment" --root ~/notes

# Check index status
cargo run -p scout-cli -- status --root ~/notes
```

Scout crawls `~/notes`, builds the wikilink graph, and is ready to answer. Ask it
something that spans several notes and watch it walk the graph to the right
material — then close the session, reopen, and it remembers what you told it.

### Ingest conversations

Convert past conversations into memory:

```sh
# Ingest a JSONL or JSON transcript
cargo run -p scout-cli -- ingest transcript.jsonl --root ~/notes

# The crawler picks it up on the next init
cargo run -p scout-cli -- init --root ~/notes
```

### Reasoning service (Qwen Cloud)

Scout comes with a stateless reasoning service that calls Qwen Cloud:

```sh
# Start the service
DASHSCOPE_API_KEY=your-key cargo run -p scout-server -- --port 8080

# Use Qwen dispatch in recall
cargo run -p scout-cli -- recall "your query" --root ~/notes \
  --dispatch qwen --service-url http://localhost:8080
```

The service stores no memory — restart loses nothing. The Qwen Cloud API call is in
`crates/scout-server/src/main.rs` → `call_qwen_cloud()`.

### Docker

```sh
# Build and run the reasoning service
DASHSCOPE_API_KEY=your-key docker compose up --build
```

### Ambient recall hook

Add this to your editor or shell harness to inject recall context before every prompt:

```sh
echo "your prompt" | ./hooks/scout-pre-submit.sh --root ~/notes
```

The hook outputs a delimited `--- SCOUT RECALL ---` block that can be prepended to
the outgoing context.

## How it works

```text
prompt → [local: parse → walk → cascade → rank → assemble] → ranked slice
       → [dispatch seam]
         ├─→ local: template answer
         └─→ [stateless service: call Qwen Cloud] → completion
       → [local: write the exchange back into your notes]
```

Three units:

1. **Scout** — the local memory binary (crawl, index, walk, rank, write-back).
2. **A stateless reasoning service** — receives one turn's slice, calls the model,
   returns the answer. Holds no memory.
3. **A dispatch seam** — the single point where local memory meets remote
   reasoning. Swap it for a fully-offline local model and Scout never touches a
   network.

See [`docs/architecture.md`](./docs/architecture.md) for the full architecture diagram.

## Demo

Run the full end-to-end arc with synthetic data:

```sh
cargo build
./scripts/demo-arc.sh
```

This exercises: crawl → ingest → recall → write-back → cross-session recall.
All data is synthetic — no real user vault is used.

## Architecture

See [`docs/architecture.md`](./docs/architecture.md) for the complete architecture
diagram with component descriptions and data flow.

## Provenance

Scout is carved out of the `bastion-brain` + `bastion-vault` engine — a weightless,
graph-walk grounding system. The architecture was specified by one model;
the implementation was built by **Qwen** for the Qwen Cloud Global AI Hackathon
2026 (Track 1: MemoryAgent).

## License

MIT — see [`LICENSE`](./LICENSE).
