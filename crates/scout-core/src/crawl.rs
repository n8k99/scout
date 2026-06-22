//! Markdown crawler — discovers files, extracts wikilinks, builds the index.

use crate::config::ScoutConfig;
use crate::types::{Edge, Index, Node};
use anyhow::Result;
use ignore::WalkBuilder;
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Crawls a markdown root and builds the wikilink index.
#[derive(Clone)]
pub struct Crawler {
    config: ScoutConfig,
}

impl Crawler {
    pub fn new(config: ScoutConfig) -> Self {
        Self { config }
    }

    /// Try to load a cached index.
    pub fn load_cache(&self) -> Result<Index> {
        let cache_path = self.config.cache_path();
        if !cache_path.exists() {
            anyhow::bail!("No cache at {}", cache_path.display());
        }
        let data = fs::read(&cache_path)?;
        let index: Index = postcard::from_bytes(&data)?;
        Ok(index)
    }

    /// Save index to cache.
    pub fn save_cache(&self, index: &Index) -> Result<()> {
        let cache_path = self.config.cache_path();
        fs::create_dir_all(cache_path.parent().unwrap())?;
        let data = postcard::to_allocvec(index)?;
        fs::write(&cache_path, data)?;
        Ok(())
    }

    /// Load cache if available, otherwise build fresh.
    pub fn load_or_build(&self) -> Result<Index> {
        match self.load_cache() {
            Ok(index) => Ok(index),
            Err(_) => self.build(),
        }
    }

    /// Build a fresh index from the markdown root.
    /// Uses parallel file reading, parallel resolution map building, and
    /// parallel edge resolution for speed on large corpora.
    pub fn build(&self) -> Result<Index> {
        let files = self.discover_files(&self.config.root)?;

        eprintln!("Discovered {} markdown files", files.len());

        // Phase 1: Parallel file reading — extract metadata only (no bodies)
        // Read only first 8KB — enough for frontmatter + most wikilinks
        use std::sync::atomic::{AtomicUsize, Ordering};
        let progress = AtomicUsize::new(0);
        let total = files.len();
        let chunk_size = std::cmp::max(1, total / (rayon::current_num_threads() * 4));

        let parsed: Vec<_> = files
            .par_chunks(chunk_size)
            .flat_map(|chunk| {
                chunk.iter()
                    .filter_map(|file_path| {
                        let file = match File::open(file_path) {
                            Ok(f) => f,
                            Err(_) => return None,
                        };
                        let mut buffer = String::with_capacity(8192);
                        let reader = std::io::BufReader::new(file);
                        let mut handle = reader.take(8192);
                        if handle.read_to_string(&mut buffer).is_err() {
                            return None;
                        }
                        let (title, _) = parse_frontmatter_and_body(&buffer);
                        let links = extract_links(&buffer);
                        progress.fetch_add(1, Ordering::Relaxed);
                        Some((file_path.clone(), title, links))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();

        let read_count = progress.load(Ordering::Relaxed);
        eprintln!("Parsed {} of {} files ({:.0}% readable)", read_count, total, (read_count as f64 / total as f64) * 100.0);

        // Phase 2: Build parallel resolution map (title/id/stem → path)
        let resolution: HashMap<String, PathBuf> = parsed.par_iter()
            .flat_map(|(path, title, _)| {
                let mut entries = Vec::new();
                let title_key = title.to_lowercase();
                if !title_key.is_empty() {
                    entries.push((title_key, path.clone()));
                }
                let id_key = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if !id_key.is_empty() {
                    entries.push((id_key, path.clone()));
                }
                entries
            })
            .collect();

        let resolution = Arc::new(resolution);

        // Phase 3: Build Index (metadata only, no bodies)
        let mut index = Index::new();

        // Add all nodes and build inverse link map
        for (path, title, links) in parsed {
            let node = Node::new(path.clone(), title.clone(), links.clone());
            index.add_node(node);
            // Register each wikilink in the inverse map
            for link in &links {
                index.register_link(link, path.clone());
            }
        }

        eprintln!("Added {} nodes to index", index.len());

        // Phase 4: Parallel edge resolution using the shared resolution map
        let path_to_index: HashMap<PathBuf, String> = index.nodes()
            .map(|n| {
                let id = if n.title.is_empty() {
                    n.path.file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                } else {
                    n.title.clone()
                };
                (n.path.clone(), id)
            })
            .collect();
        let path_to_index = Arc::new(path_to_index);

        // Collect nodes into a Vec for parallel iteration
        let node_data: Vec<_> = index.nodes()
            .map(|n| (n.path.clone(), n.outgoing_links.clone()))
            .collect();

        // Parallel edge resolution
        let edges: Vec<_> = node_data.par_iter()
            .flat_map(|(source, links)| {
                links.iter()
                    .filter_map(|link| {
                        let key = link.trim().to_lowercase();
                        // Direct lookup in resolution map
                        if let Some(resolved) = resolution.get(&key) {
                            return Some(resolved.clone());
                        }
                        // Try without .md extension
                        let without_ext = key.strip_suffix(".md").unwrap_or(&key);
                        if without_ext != key {
                            if let Some(resolved) = resolution.get(without_ext) {
                                return Some(resolved.clone());
                            }
                        }
                        // Try adding .md extension
                        let with_ext = format!("{}.md", key);
                        if let Some(resolved) = resolution.get(&with_ext) {
                            return Some(resolved.clone());
                        }
                        None
                    })
                    .filter(|resolved| path_to_index.contains_key(resolved))
                    .map(move |target| (source.clone(), target))
                    .collect::<Vec<_>>()
            })
            .collect();

        eprintln!("Resolved {} edges", edges.len());

        // Phase 5: Insert all edges
        for (source, target) in edges {
            index.add_edge(Edge::new(source, target));
        }

        eprintln!("Index built: {} nodes, {} edges", index.len(), index.edge_count());
        Ok(index)
    }

    /// Discover markdown files recursively.
    /// Crawls all non-hidden directories by default.
    /// Skips known-bloat directories (node_modules, target, .git, etc.).
    fn discover_files(&self, root: &Path) -> Result<Vec<std::path::PathBuf>> {
        let mut walker = WalkBuilder::new(root);
        walker
            .git_ignore(false)
            .hidden(true)
            .require_git(false);

        // Always skip only build/tool/version-control bloat — never user data directories
        let always_skip = [
            // Build/tool bloat
            "node_modules",
            "target",
            "dist",
            "build",
            "__pycache__",
            ".venv",
            "venv",
            ".next",
            ".nuxt",
            ".parcel-cache",
            ".turbo",
            ".swc",
            // Version control & caches
            ".git",
            ".dolt",
            "dolt-db",
            "doltgres-data",
            // App-specific caches
            ".obsidian",
            ".trash",
            ".scout",
            ".cache",
        ];

        // Filter entries — skip known-bloat directories at any depth
        walker.filter_entry(move |e| {
            if let Some(name) = e.file_name().to_str() {
                if always_skip.contains(&name) {
                    return false;
                }
            }
            true
        });

        let mut files = Vec::new();
        for entry in walker.build() {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };
            if !entry.file_type().map(|ft| ft.is_file()).unwrap_or(false) {
                continue;
            }
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext == "md" || ext == "markdown" {
                files.push(path.to_path_buf());
            }
        }

        files.sort();
        Ok(files)
    }
}

/// Parse frontmatter (YAML between `---` delimiters) and extract title + body.
pub(crate) fn parse_frontmatter_and_body(content: &str) -> (String, String) {
    let lines: Vec<&str> = content.lines().collect();

    // Check for YAML frontmatter
    if lines.first().map(|l| l.trim()) == Some("---") {
        let mut end_idx = None;
        for (i, line) in lines.iter().enumerate().skip(1) {
            if line.trim() == "---" {
                end_idx = Some(i);
                break;
            }
        }

        if let Some(end) = end_idx {
            // Extract title from frontmatter
            let mut title: Option<String> = None;
            for line in &lines[1..end] {
                if let Some(rest) = line.strip_prefix("title:") {
                    let raw = rest.trim().trim_matches('"').trim_matches('\'');
                    title = Some(raw.to_string());
                }
            }

            let body = lines[end + 1..].join("\n");
            let title = title.unwrap_or_else(|| {
                // Title will be set by caller from filename if not in frontmatter
                String::new()
            });
            return (title, body);
        }
    }

    // No frontmatter: entire content is body
    (String::new(), content.to_string())
}

/// Extract [[wikilink]] targets from markdown body, ignoring fenced code blocks.
pub fn extract_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let re = Regex::new(r"\[\[([^\]]+)\]\]").unwrap();
    let mut in_code_block = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            continue;
        }
        if in_code_block {
            continue;
        }

        for cap in re.captures_iter(line) {
            let raw = cap.get(1).unwrap().as_str();
            // Handle pipe syntax: [[target|display]]
            let target = if let Some((t, _)) = raw.split_once('|') {
                t.trim().to_string()
            } else {
                raw.trim().to_string()
            };
            if !target.is_empty() {
                links.push(target);
            }
        }
    }

    links
}

/// Derive a title from a filename (stem, with hyphens/underscores → spaces).
pub fn filename_title(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy())
        .map(|s| {
            s.replace('-', " ")
                .replace('_', " ")
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    if i == 0 {
                        c.to_uppercase().to_string()
                    } else {
                        c.to_string()
                    }
                })
                .collect::<String>()
        })
        .unwrap_or_default()
}
