---
name: large-scale-rust-crawl
description: Optimize Rust filesystem crawls for 10k+ files using rayon, ignore crate, and partial reads
source: auto-skill
extracted_at: '2026-06-20T19:20:59.637Z'
---

# Large-Scale Rust Crawl Optimization

When crawling 10k+ files in Rust, sequential I/O and per-file rayon overhead make
the crawl O(n) painfully slow. These optimizations reduce crawl time from timeout
to minutes on 79k files.

## 1. Use `par_chunks` instead of `par_iter` for file I/O

`par_iter().filter_map()` creates a rayon task per file — too much overhead at scale.
Use `par_chunks()` to batch files into chunks sized to your thread count:

```rust
use rayon::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

let total = files.len();
let chunk_size = std::cmp::max(1, total / (rayon::current_num_threads() * 4));

let parsed: Vec<_> = files
    .par_chunks(chunk_size)
    .flat_map(|chunk| {
        chunk.iter()
            .filter_map(|file_path| { /* read file */ })
            .collect::<Vec<_>>()
    })
    .collect();
```

**Why it matters:** With 79k files, `par_iter` takes 5+ minutes; `par_chunks`
reduces it to under 3 minutes (reading only 8KB per file).

## 2. Partial file reads — read only what you need

Most markdown files have frontmatter and wikilinks in the first 2KB. Reading the
full file is wasteful for index building:

```rust
use std::fs::File;
use std::io::{BufReader, Read};

let file = File::open(file_path)?;
let mut buffer = String::with_capacity(8192);
let mut handle = BufReader::new(file).take(8192);
handle.read_to_string(&mut buffer)?;
// Parse frontmatter and extract links from partial content
```

**Trade-off:** Body content is lost. Solutions:
- Lazy-load full content on recall for matched nodes
- Increase the read size if your notes are longer
- Do a two-pass: partial crawl for index, full read on access

## 3. `ignore::WalkBuilder` — use `filter_entry` on the builder, not the walk

The `filter_entry` method must be called on `WalkBuilder` BEFORE `build()`:

```rust
let mut walker = WalkBuilder::new(root);
walker.git_ignore(false).hidden(true).require_git(false);

// Call filter_entry on the builder, then build
walker.filter_entry(move |e| {
    if let Some(name) = e.file_name().to_str() {
        if ALWAYS_SKIP.contains(&name) { return false; }
    }
    true
});

for entry in walker.build() { /* ... */ }
```

**Gotcha:** `filter_entry` is available on `WalkBuilder`, not on `Walk`. Calling it
after `build()` fails to compile.

## 4. Skip known-bloat directories at any depth

Use `filter_entry` to skip directories like `node_modules`, `target`, `.git`, etc.
at any nesting level — not just at the root:

```rust
const ALWAYS_SKIP: &[&str] = &[
    "node_modules", "target", "dist", "build",
    ".git", ".dolt", "dolt-db", "doltgres-data",
    "__pycache__", ".venv", "venv", ".obsidian", ".trash",
    ".scout", ".cache", ".next", ".nuxt", ".parcel-cache",
];
```

## 5. Avoid O(n²) resolution fallback

When building a resolution map for 79k nodes, a partial-match fallback that iterates
the entire map for every link is catastrophic. Use only O(1) HashMap lookups:

```rust
// Direct lookup
if let Some(resolved) = resolution.get(&key) { return Some(resolved.clone()); }
// Try without .md extension
let without_ext = key.strip_suffix(".md").unwrap_or(&key);
if let Some(resolved) = resolution.get(without_ext) { return Some(resolved.clone()); }
// Try adding .md
let with_ext = format!("{}.md", key);
if let Some(resolved) = resolution.get(&with_ext) { return Some(resolved.clone()); }
```

**Never** iterate the resolution map for partial matches at scale — it's O(n) per
link, making total resolution O(n * links) which is catastrophic.

## 6. Parallelize edge resolution with shared resolution map

Build a shared `Arc<HashMap>` resolution map, then parallelize edge computation:

```rust
let resolution = Arc::new(resolution);
let path_to_index = Arc::new(path_to_index);

let edges: Vec<_> = node_data.par_iter()
    .flat_map(|(source, links)| {
        links.iter()
            .filter_map(|link| resolution.get(link.trim().to_lowercase()))
            .filter(|resolved| path_to_index.contains_key(resolved))
            .map(move |target| (source.clone(), target.clone()))
            .collect::<Vec<_>>()
    })
    .collect();
```

This makes resolution O(links/threads) instead of O(links).

## 7. Add inverse link map for O(1) seed matching

When you can't afford full body text scanning at scale (O(n * words)), build an
inverse link map during index construction:

```rust
pub struct Index {
    inverse_links: HashMap<String, HashSet<PathBuf>>,  // link text → nodes using it
}

pub fn register_link(&mut self, link: &str, source: PathBuf) {
    self.inverse_links
        .entry(link.to_lowercase())
        .or_default()
        .insert(source);
}

pub fn find_nodes_with_link(&self, link: &str) -> Vec<PathBuf> {
    self.inverse_links
        .get(&link.to_lowercase())
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default()
}
```

**Why it matters:** Finding "which notes mention [[Orbis]]?" is O(1) instead of
O(n * links_per_node). For 79k files with 371k edges, this is the difference
between seconds and minutes.

## 8. Separate index metadata from document content (lazy-body pattern)

At 79k files, storing full bodies in the index is the primary bottleneck. Instead:

```rust
// Node stores only metadata
pub struct Node {
    pub path: PathBuf,
    pub title: String,
    pub outgoing_links: Vec<String>,
    // NO body — bodies are lazy-loaded
}

impl Node {
    pub fn load_body(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok()
    }
}
```

Crawl reads only 8KB per file. Recall walks the graph (in memory), then lazy-loads
bodies only for the top-ranked nodes that fit the budget. This reduces crawl time
from 5+ min to ~2m47s and cache size from 178MB to ~10MB.

See also: `auto-skill-lazy-body-index-architecture` for the full pattern.

## Performance summary

| Approach | 79k files | Notes |
|----------|-----------|-------|
| Sequential read | >5 min (timeout) | Single-threaded `fs::read_to_string` |
| `par_iter` | ~4 min | Per-file rayon overhead |
| `par_chunks` + partial read | ~2m47s | 8KB read, chunked parallelism |
| Cached load (metadata only) | <1s | bincode deserialization of ~10MB |
| Cached load (full bodies) | 5-10s | bincode deserialization of 178MB |
