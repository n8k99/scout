---
name: rust-implementation-gotchas
description: Common Rust pitfalls encountered building Scout from scratch — borrow checker, raw string regex, tokio traits, and multi-crate workspace patterns.
source: auto-skill
extracted_at: '2026-06-20T17:50:02.221Z'
---

# Rust Implementation Gotchas

Patterns and pitfalls discovered while building a multi-crate Rust workspace (scout-core, scout-cli, scout-server) from scratch. These are reusable lessons for future Rust projects.

## 1. Borrow checker: don't hold immutable borrows across mutable method calls

**Problem:** Calling `index.get(path)` borrows `index` immutably. If you iterate over fields of the returned reference and then call `index.add_edge()` (which takes `&mut self`), the compiler rejects it.

```rust
// WRONG — borrow conflict
for (file_path, _) in &file_bodies {
    if let Some(node) = index.get(file_path) {  // immutable borrow
        for link_target in &node.outgoing_links { // immutable borrow still active
            index.add_edge(...);  // ERROR: needs &mut, but immutable borrow exists
        }
    }
}

// RIGHT — clone the data you need before mutating
for (file_path, _) in &file_bodies {
    let links = if let Some(node) = index.get(file_path) {
        node.outgoing_links.clone()  // release borrow here
    } else {
        continue;
    };
    for link_target in &links {
        index.add_edge(...);  // OK — no active immutable borrow
    }
}
```

**Rule:** When you need to read from a collection and then mutate it, clone the data you need in the read phase, then mutate in a separate phase.

## 2. Rust raw strings (`r"..."`) don't support escaped quotes

**Problem:** In a raw string literal `r"..."`, backslash-quote `\"` is NOT an escape sequence — it's literal backslash + quote. The Rust parser sees `\"` as `"` ending the string, followed by a stray `\`.

```rust
// WRONG — compilation error
r"(?i)(?:api_key)\s*[:=]\s*[\"']?[a-zA-Z0-9]{16,}"
//                          ^ Rust sees \" as end of string

// RIGHT — use character classes instead
r"(?i)(?:api_key)\s*[:=]\s*[a-zA-Z0-9\-_.]{16,}"
// Or use non-raw strings with proper escaping
"(?i)(?:api_key)\\s*[:=]\\s*[\"']?[a-zA-Z0-9\\-_.]{16,}"
```

**Rule:** In `r"..."` regex patterns, avoid `\"` and `\'`. Use simplified character classes that don't need quotes, or switch to regular strings with double-escaped backslashes.

## 3. Tokio trait methods require the trait in scope at call site

**Problem:** `AsyncWriteExt` provides `write_all()` and `flush()` for `OwnedWriteHalf`. Even if imported in `main()`, it must be imported in each function that uses these methods.

```rust
// WRONG — trait not in scope in helper function
use tokio::io::AsyncReadExt; // only ReadExt, missing WriteExt

async fn send_response(writer: &mut OwnedWriteHalf, ...) {
    writer.write_all(...).await?;  // ERROR: no method found
}

// RIGHT — import at top of file
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn send_response(writer: &mut OwnedWriteHalf, ...) {
    writer.write_all(...).await?;  // OK
}
```

**Rule:** Tokio async I/O traits must be in scope where the methods are called, not just in main. Use module-level imports, not function-local ones.

## 4. Empty strings cause false matches in resolution/lookup maps

**Problem:** If a node has no title (empty string), registering it in a resolution map with `""` as a key means every query "contains" the empty key during partial matching.

```rust
// WRONG — empty key matches everything
let title_key = node.title.to_lowercase(); // "" for orphan nodes
self.resolution.insert(title_key, path.clone());

// Later, resolve("anything") checks k.contains(&target) and "" contains everything

// RIGHT — skip empty keys
if !title_key.is_empty() {
    self.resolution.insert(title_key, path.clone());
}
```

**Rule:** Never insert empty strings as keys in resolution/lookup maps. Guard all insertions with `!key.is_empty()` and skip empty keys during iteration.

## 5. Multi-crate workspace: `cargo run` is ambiguous

**Problem:** When a workspace has multiple binaries, `cargo run -- <args>` fails with "could not determine which binary to run."

```sh
# WRONG
cargo run -- recall "query" --root ~/notes
# error: could not determine which binary to run

# RIGHT
cargo run -p scout-cli -- recall "query" --root ~/notes
# or set a default in Cargo.toml:
# [package]
# default-run = "scout"
```

**Rule:** Always specify the package with `-p <crate-name>` when running binaries in a multi-crate workspace. Alternatively, set `default-run` in the workspace root `Cargo.toml`.

## 6. `env!()` vs `std::env::var()` in tests

**Problem:** `env!("CARGO_BIN_EXE_name")` is a compile-time macro that only works in the crate that defines the binary. In a different crate's tests, it fails.

```rust
// WRONG — in scout-core tests (different crate from scout-cli)
let scout_bin = env!("CARGO_BIN_EXE_scout");
// ERROR: environment variable not defined at compile time

// RIGHT — use std::env::var at runtime or `cargo run`
let output = Command::new("cargo")
    .args(["run", "-p", "scout-cli", "--", "ingest", ...])
    .output()?;
```

**Rule:** `env!()` macros resolve at compile time of the current crate. For cross-crate binary references in tests, use `Command::new("cargo").args(["run", "-p", ...])`.

## 7. `.gitignore` globs: `**/Dir/` is broader than you think

**Problem:** `testdata/**/Scout/` excludes the `Scout/` directory in `testdata/corpus/` AND `testdata/demo-corpus/`. This means the demo corpus's ingested records aren't indexed by the crawler (they're gitignored).

```
# TOO BROAD — excludes Scout/ under ALL testdata subdirectories
testdata/**/Scout/

# BETTER — exclude only the test corpus cache
testdata/corpus/.scout/
testdata/corpus/Scout/
# Leave demo-corpus/Scout/ uncached for demo script
```

**Rule:** Be precise with `.gitignore` globs. `**/` recurses through all subdirectories — use explicit paths when only specific subdirectories should be ignored.
