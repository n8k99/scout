---
name: lazy-body-index-architecture
description: Index only metadata (path, title, wikilinks) and lazy-load full document bodies on demand — reduces crawl time 10x and cache size from 178MB to ~10MB for 80k files
source: auto-skill
extracted_at: '2026-06-20T19:51:03.262Z'
---

# Lazy-Body Index Architecture

When indexing 10k+ markdown files, storing full document bodies in the index is the
primary bottleneck — both for crawl time (reading all files) and cache size (storing
all content in memory and on disk). The solution: separate index metadata from
document content, loading bodies only when needed.

## The Problem

| Metric | Full-body index | Metadata-only index |
|--------|----------------|---------------------|
| Crawl time (79k files) | ~5 min (reads every file fully) | ~2m47s (reads 8KB per file) |
| Cache size | 178MB | ~10MB |
| Recall time | 3 min (deserializes all bodies) | seconds (walks graph, loads N bodies) |

## The Pattern

### 1. Node stores only metadata

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub path: PathBuf,           // File location
    pub title: String,           // From frontmatter or filename
    pub outgoing_links: Vec<String>,  // Wikilink targets
    // NO body field — bodies are lazy-loaded
}

impl Node {
    pub fn load_body(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok()
    }
}
```

### 2. Crawl reads only enough for metadata

```rust
// Read first 8KB — sufficient for frontmatter + most wikilinks
let file = File::open(file_path)?;
let mut buffer = String::with_capacity(8192);
let mut handle = BufReader::new(file).take(8192);
handle.read_to_string(&mut buffer)?;

let (title, _) = parse_frontmatter_and_body(&buffer);
let links = extract_links(&buffer);
let node = Node::new(path.clone(), title, links);
```

### 3. Index stores inverse link map for O(1) seed matching

```rust
pub struct Index {
    nodes: HashMap<PathBuf, Node>,
    backlinks: HashMap<PathBuf, HashSet<PathBuf>>,
    resolution: HashMap<String, PathBuf>,
    inverse_links: HashMap<String, HashSet<PathBuf>>,  // link text → nodes using it
}
```

The inverse link map enables O(1) lookup of "which nodes mention [[ThisLink]]?"
without iterating all nodes.

### 4. Recall: walk graph → lazy-load bodies for ranked nodes only

```rust
// Graph walk is fast — no disk I/O, just HashMap traversals
let walked = self.walk(index, &seeds);  // O(edges) in memory
let scored = self.cascade(index, &walked);

// Only load bodies for nodes that make the budget cut
for (path, score, depth) in sorted {
    if let Some(node) = index.get(&path) {
        if let Some(body) = node.load_body() {  // Read from disk ONCE per matched node
            if budget.fits(current_len, body.len()) {
                // Include in results
            }
        }
    }
}
```

### 5. Seed matching uses inverse links, not body text

Body text matching is O(n * words) — too expensive for 80k files. Instead:

```rust
// Title match: O(n) once, during seed discovery
if query_lower.contains(&node.title.to_lowercase()) {
    seeds.push(SeedMatch { path, confidence: 1.0 });
}

// Wikilink match: O(1) via inverse_links map
for path in index.find_nodes_with_link("Orbis") {
    seeds.push(SeedMatch { path, confidence: 0.5 });
}
```

## Trade-offs

| What you lose | What you gain |
|--------------|--------------|
| No full-text search across bodies | 10x faster crawl, 95% smaller cache |
| Recall reads bodies from disk | Only reads N files, not all 80k |
| Partial reads miss links beyond 8KB | Most wikilinks are in first 2KB |

## When this pattern applies

- Document indexing systems (Obsidian, Logseq, knowledge bases)
- Search engines where crawl speed matters more than exhaustive indexing
- Any system where "find relevant docs" is cheaper than "scan all doc contents"
- Memory-constrained environments where the index must fit in RAM

## Cache format

Store metadata-only in the cache (bincode or postcard):
- Nodes: path + title + links (no body)
- Edges: source → target pairs
- Resolution map: link text → path
- Inverse links: link text → set of sources

A 79k-file index is ~10MB metadata-only vs 178MB with full bodies.
