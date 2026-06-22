//! Core domain types for Scout.

use serde::{Serialize, Deserialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A single markdown node in the graph.
/// Bodies are lazy-loaded on recall — the index stores only metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    /// Absolute path to the markdown file.
    pub path: PathBuf,
    /// Display title: frontmatter `title:` field, or filename slug.
    pub title: String,
    /// Wikilink targets extracted from body (e.g. ["Architecture", "Deployment"]).
    pub outgoing_links: Vec<String>,
}

impl Node {
    pub fn new(path: PathBuf, title: String, outgoing_links: Vec<String>) -> Self {
        Self { path, title, outgoing_links }
    }

    /// A stable identifier for this node (filename stem, lowercased).
    pub fn id(&self) -> String {
        self.path
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    }

    /// Lazily load the full body content from disk.
    pub fn load_body(&self) -> Option<String> {
        std::fs::read_to_string(&self.path).ok()
    }
}

/// A directed edge in the wikilink graph.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Edge {
    pub source: PathBuf,
    pub target: PathBuf,
}

impl Edge {
    pub fn new(source: PathBuf, target: PathBuf) -> Self {
        Self { source, target }
    }
}

/// The complete index: nodes, edges, and backlink map.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Index {
    nodes: HashMap<PathBuf, Node>,
    edges: Vec<Edge>,
    /// Map: target path → set of source paths that link to it.
    backlinks: HashMap<PathBuf, HashSet<PathBuf>>,
    /// Map: link target string (lowercased) → resolved file path.
    resolution: HashMap<String, PathBuf>,
    /// Inverse link map: wikilink text → set of nodes that use it as an outgoing link.
    /// Used for fast seed matching when the link doesn't resolve to a file.
    inverse_links: HashMap<String, HashSet<PathBuf>>,
}

impl Index {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
            backlinks: HashMap::new(),
            resolution: HashMap::new(),
            inverse_links: HashMap::new(),
        }
    }

    /// Number of nodes in the index.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Number of directed edges.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Add a node to the index.
    pub fn add_node(&mut self, node: Node) {
        let path = node.path.clone();
        // Register resolution: by title (lowercased) and by id
        let title_key = node.title.to_lowercase();
        if !title_key.is_empty() {
            self.resolution.insert(title_key, path.clone());
        }
        let id_key = node.id();
        if !id_key.is_empty() {
            self.resolution.insert(id_key, path.clone());
        }
        // Also register filename stem without extension
        if let Some(stem) = path.file_stem() {
            let stem_str = stem.to_string_lossy().to_lowercase();
            if !stem_str.is_empty() {
                self.resolution.insert(stem_str, path.clone());
            }
        }
        self.nodes.insert(path, node);
    }

    /// Add a directed edge.
    pub fn add_edge(&mut self, edge: Edge) {
        self.backlinks
            .entry(edge.target.clone())
            .or_default()
            .insert(edge.source.clone());
        self.edges.push(edge);
    }

    /// Get a node by path.
    pub fn get(&self, path: &Path) -> Option<&Node> {
        self.nodes.get(path)
    }

    /// Iterate over all nodes.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// Iterate over all edges.
    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.edges.iter()
    }

    /// Get all nodes that link TO the given path (inbound edges).
    pub fn backlinks(&self, path: &Path) -> Vec<PathBuf> {
        self.backlinks
            .get(path)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Resolve a wikilink target string to a file path.
    /// Tries exact match first, then .md variant, then partial.
    pub fn resolve(&self, target: &str) -> Option<PathBuf> {
        let key = target.trim().to_lowercase();
        if key.is_empty() {
            return None;
        }
        // Exact match
        if let Some(path) = self.resolution.get(&key) {
            return Some(path.clone());
        }
        // Fuzzy: try stripping/adding .md
        let without_ext = key.strip_suffix(".md").unwrap_or(&key);
        for (k, v) in &self.resolution {
            if k.is_empty() {
                continue;
            }
            if k == without_ext || k.strip_suffix(".md").map(|s| s == without_ext).unwrap_or(false) {
                return Some(v.clone());
            }
        }
        // Partial: check if any resolution key contains the target
        for (k, v) in &self.resolution {
            if k.is_empty() {
                continue;
            }
            if k.contains(&without_ext) || without_ext.contains(k) {
                return Some(v.clone());
            }
        }
        None
    }

    /// Resolve a wikilink target with exact matching only.
    /// Used for explicit [[wikilink]] queries where partial matches are wrong.
    pub fn resolve_exact(&self, target: &str) -> Option<PathBuf> {
        let key = target.trim().to_lowercase();
        if key.is_empty() {
            return None;
        }
        // Exact match only — no partial/substring
        if let Some(path) = self.resolution.get(&key) {
            return Some(path.clone());
        }
        // Try with .md suffix
        let with_ext = format!("{}.md", key);
        if let Some(path) = self.resolution.get(&with_ext) {
            return Some(path.clone());
        }
        // Try without .md suffix
        let without_ext = key.strip_suffix(".md").unwrap_or(&key);
        if let Some(path) = self.resolution.get(without_ext) {
            return Some(path.clone());
        }
        None
    }

    /// Get mutable access to all nodes (for iteration during builds).
    pub fn nodes_mut(&mut self) -> &mut HashMap<PathBuf, Node> {
        &mut self.nodes
    }

    /// Check if a path exists in the index.
    pub fn contains(&self, path: &Path) -> bool {
        self.nodes.contains_key(path)
    }

    /// Get a reference to the resolution map for edge resolution during updates.
    pub fn resolution(&self) -> &HashMap<String, PathBuf> {
        &self.resolution
    }

    /// Register a wikilink in the inverse map for fast seed matching.
    pub fn register_link(&mut self, link: &str, source: PathBuf) {
        self.inverse_links
            .entry(link.to_lowercase())
            .or_default()
            .insert(source);
    }

    /// Find all nodes that have a specific wikilink in their outgoing links.
    /// O(1) lookup via the inverse link map.
    pub fn find_nodes_with_link(&self, link: &str) -> Vec<PathBuf> {
        self.inverse_links
            .get(&link.to_lowercase())
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Update or insert a single file into the index.
    /// Reads metadata from the given content, removes stale edges/links for this
    /// path, then inserts the updated node and resolves its wikilinks.
    pub fn update_file(&mut self, path: &Path, content: &str, resolution: &HashMap<String, PathBuf>) {
        let path = path.to_path_buf();

        // If node already exists, remove its old inverse links and edges first
        if let Some(old_node) = self.nodes.get(&path) {
            for link in &old_node.outgoing_links {
                if let Some(sources) = self.inverse_links.get_mut(&link.to_lowercase()) {
                    sources.remove(&path);
                }
            }
            // Remove edges where this path is the source
            self.edges.retain(|e| e.source != path);
            // Remove this path from backlinks (edges where it was the target)
            self.backlinks.remove(&path);
            for sources in self.backlinks.values_mut() {
                sources.remove(&path);
            }
        }

        // Clean old resolution entries pointing to this path
        self.resolution.retain(|_, v| v != &path);

        // Extract metadata
        let (title, body) = crate::crawl::parse_frontmatter_and_body(content);
        let links = crate::crawl::extract_links(&body);

        // Create or update the node
        let node = Node::new(path.clone(), title.clone(), links.clone());
        self.add_node(node);

        // Register inverse links
        for link in &links {
            self.register_link(link, path.clone());
        }

        // Resolve edges using the provided resolution map
        for link in &links {
            let key = link.trim().to_lowercase();
            if let Some(resolved) = resolution.get(&key) {
                if self.nodes.contains_key(resolved) {
                    self.add_edge(Edge::new(path.clone(), resolved.clone()));
                }
            }
            // Try without/with .md extension
            let without_ext = key.strip_suffix(".md").unwrap_or(&key);
            if without_ext != key {
                if let Some(resolved) = resolution.get(without_ext) {
                    if self.nodes.contains_key(resolved) {
                        self.add_edge(Edge::new(path.clone(), resolved.clone()));
                    }
                }
            }
            let with_ext = format!("{}.md", key);
            if let Some(resolved) = resolution.get(&with_ext) {
                if self.nodes.contains_key(resolved) {
                    self.add_edge(Edge::new(path.clone(), resolved.clone()));
                }
            }
        }
    }

    /// Remove a file from the index entirely.
    /// Strips the node, all edges (as source and target), backlinks,
    /// resolution entries, and inverse link registrations.
    pub fn deindex_file(&mut self, path: &Path) {
        let path = path.to_path_buf();

        // Remove inverse links for this node's wikilinks
        if let Some(node) = self.nodes.get(&path) {
            for link in &node.outgoing_links {
                if let Some(sources) = self.inverse_links.get_mut(&link.to_lowercase()) {
                    sources.remove(&path);
                }
            }
        }

        // Remove the node
        self.nodes.remove(&path);

        // Remove all edges where this path is source or target
        self.edges.retain(|e| e.source != path && e.target != path);

        // Remove this path from all backlinks sets
        self.backlinks.remove(&path);
        for sources in self.backlinks.values_mut() {
            sources.remove(&path);
        }

        // Clean resolution entries pointing to this path
        self.resolution.retain(|_, v| v != &path);
    }
}

/// A ranked node in a recall result.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RankedNode {
    pub path: PathBuf,
    pub score: f64,
    pub depth: usize,
    pub title: String,
    pub body: String,
}

/// The assembled payload sent to reasoning.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Payload {
    /// Ranked nodes that fit within the token budget.
    pub ranked: Vec<RankedNode>,
    /// The original user query.
    pub query: String,
    /// Total character count of all node bodies in the payload.
    pub total_text_len: usize,
    /// Token estimate (chars / 4, ceiling).
    pub token_estimate: usize,
}

impl Payload {
    pub fn new(ranked: Vec<RankedNode>, query: String) -> Self {
        let total_text_len = ranked.iter().map(|n| n.body.len()).sum();
        let token_estimate = TokenBudget::chars_to_tokens(total_text_len);
        Self { ranked, query, total_text_len, token_estimate }
    }

    /// Number of ranked nodes.
    pub fn ranked_len(&self) -> usize {
        self.ranked.len()
    }

    /// Total character count of ranked node bodies.
    pub fn total_text_len(&self) -> usize {
        self.total_text_len
    }

    /// Token estimate (chars / 4, ceiling).
    pub fn token_estimate(&self) -> usize {
        self.token_estimate
    }

    /// Paths of all referenced nodes (for write-back).
    pub fn referenced_paths(&self) -> Vec<PathBuf> {
        self.ranked.iter().map(|n| n.path.clone()).collect()
    }

    /// Formatted context block for prompt injection.
    pub fn context_text(&self) -> String {
        let mut out = String::new();
        out.push_str("--- SCOUT RECALL ---\n");
        for node in &self.ranked {
            out.push_str(&format!("\n## {} (score: {:.2}, depth: {})\n", node.title, node.score, node.depth));
            out.push_str(&format!("Source: {}\n\n", node.path.display()));
            out.push_str(&node.body);
            out.push_str("\n---\n");
        }
        out.push_str("--- END RECALL ---\n");
        out
    }
}

/// Token budget configuration.
/// Counts tokens via chars/4 estimate (no tokenizer dependency).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenBudget {
    /// Maximum token count for the assembled payload.
    /// Each token ≈ 4 characters (chars / 4, ceiling).
    pub max_tokens: usize,
}

impl TokenBudget {
    pub fn new(max_tokens: usize) -> Self {
        Self { max_tokens }
    }

    pub fn default_budget() -> Self {
        Self { max_tokens: 2000 }
    }

    /// Convert character count to token estimate (chars / 4, ceiling).
    pub fn chars_to_tokens(chars: usize) -> usize {
        (chars as f64 / 4.0).ceil() as usize
    }

    /// Check if adding text would exceed the token budget.
    pub fn fits(&self, current_chars: usize, additional_chars: usize) -> bool {
        let total_chars = current_chars + additional_chars;
        Self::chars_to_tokens(total_chars) <= self.max_tokens
    }
}

impl Default for TokenBudget {
    fn default() -> Self {
        Self::default_budget()
    }
}

/// A seed match from query parsing.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SeedMatch {
    /// The node path that matched.
    pub path: PathBuf,
    /// Match quality: 1.0 = exact title, lower = partial/body.
    pub confidence: f64,
}
