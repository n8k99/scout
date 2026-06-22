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

## Harness integration (plugin)

Scout can plug into any agent harness — Qwen Code, Claude Code, or a custom shell
loop — via two integration paths that share the same engine:

### 1. Library crate (Rust harnesses)

Add `scout-harness` as a dependency in your project:

```toml
[dependencies]
scout-harness = { path = "path/to/scout/crates/scout-harness" }
```

Then integrate ambient recall in two lines:

```rust
use scout_harness::RecallHandle;

let handle = RecallHandle::new(std::path::PathBuf::from("~/notes"));

// On every prompt — before the model sees it:
let result = handle.recall(&prompt)?;
let context = result.context_text();  // inject into system prompt

// After the model answers — persist for future sessions:
handle.writeback(&prompt, &answer)?;
```

`RecallHandle` is `Send + Sync` — safe to share across threads in async harnesses.

### 2. CLI hook protocol (any language)

For non-Rust harnesses, shell out to the scout CLI:

```bash
# Recall — outputs structured JSON to stdout
scout recall "your prompt" --root ~/notes --format json
# => {"query":"...","nodes":[{"path":"...","title":"...","score":0.9,"depth":1,"body":"..."}],"total_chars":1234,"node_count":3}

# After the model answers — persist the exchange
scout writeback --query "your prompt" --answer "the answer" --root ~/notes
```

**Hook pattern** (pseudocode for any harness):

```
on_prompt_submit(user_prompt):
    json = run("scout recall", user_prompt, "--format", "json", "--root", NOTES_ROOT)
    context = parse_json(json).nodes.map(format_node).join("\n")
    injected_prompt = f"--- SCOUT RECALL ---\n{context}\n--- END RECALL ---\n{user_prompt}"
    return model_answer(injected_prompt)

on_model_answer(user_prompt, answer):
    run("scout", "writeback", "--query", user_prompt, "--answer", answer, "--root", NOTES_ROOT)
```

The `--format json` output schema:

| Field | Type | Description |
|---|---|---|
| `query` | string | The original query |
| `nodes` | array | Ranked nodes within token budget |
| `nodes[].path` | string | Absolute path to the source markdown file |
| `nodes[].title` | string | Display title |
| `nodes[].score` | float | Relevance score (0.0–1.0) |
| `nodes[].depth` | int | Graph walk depth from seed (0 = seed) |
| `nodes[].body` | string | Full body content |
| `total_chars` | int | Total character count of all bodies |
| `node_count` | int | Number of ranked nodes |

Exit code 0 on success, non-zero on failure — suitable for hook error handling.

### 3. Qwen Code native integration (ambient + memory replacement)

Scout plugs directly into Qwen Code's `UserPromptSubmit` hook — firing on every
prompt, injecting graph-walk recall context before the model sees the message.
This replaces Qwen Code's `MEMORY.md` loading as the primary memory mechanism:
every prompt triggers a fresh walk of your wikilink graph, surfacing the most
relevant notes regardless of what's in `MEMORY.md`.

**Setup:**

1. Build the release binary: `cargo build --release`
2. Add the hook to `~/.qwen/settings.json`:

```json
{
  "hooks": {
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/path/to/scout/hooks/qwen-recall-hook.sh",
            "name": "scout-recall",
            "timeout": 30000
          }
        ]
      }
    ]
  }
}
```

3. (Optional) Set `SCOUT_ROOT` in your environment to control the corpus root:
   - `SCOUT_ROOT=~` (default) — recall across your entire laptop
   - `SCOUT_ROOT=~/notes` — recall scoped to a specific notes folder
   - `SCOUT_BUDGET=8000` — increase the token budget (default: 4000 chars)

**How it works:** On every prompt, `scout hook` reads the hook input JSON from
stdin, runs recall against the wikilink graph, and returns the hook response with
`additionalContext` — Qwen Code appends this to your prompt before the model sees it.

**Write-back after answers:** The ambient hook injects recall context but doesn't
auto-write-back (that would be slow on every prompt). Use `scout-harness` or the
CLI `writeback` subcommand to persist exchanges after important turns:

```bash
# After a notable exchange:
scout writeback --query "what was the user's question" \
  --answer "the model's answer" --root ~/notes
```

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

Scout re-implements the `bastion-brain` + `bastion-vault` design from scratch — a weightless,
graph-walk grounding system. The architecture was specified by one model;
the implementation was built by **Qwen** for the Qwen Cloud Global AI Hackathon
2026 (Track 1: MemoryAgent).

## License

MIT — see [`LICENSE`](./LICENSE).
