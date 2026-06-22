# Scout

**A memory agent that thinks over the knowledge graph you already wrote.**

Point Scout at any folder of markdown — your Obsidian, Logseq, or plain notes — and
the hand-authored `[[wikilink]]` graph *becomes its memory*. It answers by **walking
the links you drew yourself**, under a token budget, and surfaces the right note even
when you never mention it by name. A frontier model does the reasoning; Scout does
the remembering.

**Structural recall, not statistical.** No embeddings. No vector store. No sidecar
database. No model weights of its own — and no guessing from word-frequency. Scout
retrieves over structure a human authored on purpose, across everything you've ever
written.

## Why Scout is different

Today's "memory agents" fall into two camps. Scout is neither:

- **Vector-RAG memory** embeds your whole corpus and uploads it into a cloud vector
  database — your memory lives in someone else's datacenter, retrieved by similarity
  guesswork.
- **Session-log memory** only remembers *its own transcript* of what you did in one
  project — it can replay the conversation, but it can't reach the second brain you
  spent years building.

Scout does the real job from one place:

- **It walks the graph you authored.** Retrieval is a bounded walk of your real
  `[[wikilink]]` structure — deterministic, inspectable, grounded in links a person
  drew on purpose, not cosine similarity over sentences.
- **It works across your whole vault, not one session.** Every note, every prior
  answer, every ingested conversation is one graph; a single recall can reach all of it.
- **Your memory stays on your machine.** The graph and the retrieval pipeline run
  locally — nothing persistent ever leaves your device. Only the current turn's
  ranked slice is rented to a model, and the cloud is stateless: it never sees your archive.
- **It runs in any harness.** A prompt-submit hook makes recall *ambient* — the right
  past surfaces on its own, before the model ever sees your message, in whatever tool
  you work in.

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
