//! Recall pipeline: parser → walker → cascade → ranker → assembler.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use crate::config::ScoutConfig;
use crate::types::{Index, Payload, RankedNode, SeedMatch, TokenBudget};
use anyhow::Result;
use rayon::prelude::*;

/// The full recall pipeline.
pub struct Pipeline {
    config: ScoutConfig,
}

impl Pipeline {
    pub fn new(config: ScoutConfig) -> Self {
        Self { config }
    }

    /// Run the full pipeline: parse → walk → cascade → rank → assemble.
    pub fn run(&self, index: &Index, query: &str) -> Result<Payload> {
        let seeds = self.parse_query(index, query);
        let walked = self.walk(index, &seeds);

        // Score with depth tracking
        let mut scores: HashMap<PathBuf, (f64, usize)> = HashMap::new();
        let base_score = 1.0;
        for (path, depth) in &walked {
            let score = base_score * self.config.decay.powi(*depth as i32);
            scores
                .entry(path.clone())
                .and_modify(|(existing_score, existing_depth)| {
                    if score > *existing_score {
                        *existing_score = score;
                        *existing_depth = *depth;
                    }
                })
                .or_insert((score, *depth));
        }

        let mut sorted: Vec<(PathBuf, f64, usize)> = scores
            .into_iter()
            .map(|(p, (s, d))| (p, s, d))
            .collect();
        sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

        // Rank with budget — parallel lazy-load bodies for top candidates
        let budget = TokenBudget::new(self.config.budget);

        // First pass: collect paths with their scores/depths
        let candidates: Vec<_> = sorted.into_iter()
            .filter(|(path, _, _)| index.get(path).is_some())
            .collect();

        // Parallel body loading (batch read for top candidates)
        let bodies: HashMap<PathBuf, Option<String>> = candidates.par_iter()
            .map(|(path, _, _)| {
                let body = index.get(path)
                    .and_then(|n| n.load_body());
                (path.clone(), body)
            })
            .collect();

        // Assemble ranked nodes within budget
        let mut current_len = 0;
        let mut ranked_nodes = Vec::new();

        for (path, score, depth) in candidates {
            if let Some(Some(body)) = bodies.get(&path) {
                if budget.fits(current_len, body.len()) {
                    current_len += body.len();
                    let title = index.get(&path)
                        .map(|n| if n.title.is_empty() {
                            crate::crawl::filename_title(&n.path)
                        } else {
                            n.title.clone()
                        })
                        .unwrap_or_else(|| crate::crawl::filename_title(&path));
                    ranked_nodes.push(RankedNode {
                        path,
                        score,
                        depth,
                        title,
                        body: body.clone(),
                    });
                }
            }
        }

        Ok(Payload::new(ranked_nodes, query.to_string()))
    }

    /// Parse a query string and find seed nodes in the index.
    fn parse_query(&self, index: &Index, query: &str) -> Vec<SeedMatch> {
        let mut seeds: Vec<SeedMatch> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();

        // Try exact title matches first
        for node in index.nodes() {
            let title_lower = node.title.to_lowercase();
            let query_lower = query.to_lowercase();

            if !title_lower.is_empty() && query_lower.contains(&title_lower) {
                if seen.insert(node.path.clone()) {
                    seeds.push(SeedMatch {
                        path: node.path.clone(),
                        confidence: 1.0,
                    });
                }
            }
        }

        // Try wikilink target matches (resolved or in node's outgoing_links)
        for word in query.split_whitespace() {
            // Try resolution map first
            if let Some(resolved) = index.resolve(word) {
                if seen.insert(resolved.clone()) {
                    seeds.push(SeedMatch {
                        path: resolved,
                        confidence: 0.8,
                    });
                }
            } else {
                // Fallback: find nodes that have this word as an outgoing link
                // O(1) lookup via inverse link map
                for path in index.find_nodes_with_link(word) {
                    if seen.insert(path.clone()) {
                        seeds.push(SeedMatch {
                            path,
                            confidence: 0.5,
                        });
                    }
                }
            }
        }

        // Fallback: title/ID matching (no body text — bodies are lazy-loaded on recall)
        if seeds.is_empty() {
            for word in query.split_whitespace().filter(|w| w.len() > 2) {
                if let Some(resolved) = index.resolve(word) {
                    if seen.insert(resolved.clone()) {
                        seeds.push(SeedMatch {
                            path: resolved,
                            confidence: 0.3,
                        });
                    }
                }
            }
        }

        seeds.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
        seeds
    }

    /// Bounded BFS from seed nodes through the graph (forward + backward edges).
    /// Hard-capped at config.max_walk_nodes to stay fast on large corpora.
    fn walk(&self, index: &Index, seeds: &[SeedMatch]) -> Vec<(PathBuf, usize)> {
        let mut visited: HashMap<PathBuf, usize> = HashMap::new();
        let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();

        for seed in seeds {
            if visited.len() >= self.config.max_walk_nodes {
                break;
            }
            visited.insert(seed.path.clone(), 0);
            queue.push_back((seed.path.clone(), 0));
        }

        while let Some((current, depth)) = queue.pop_front() {
            if visited.len() >= self.config.max_walk_nodes {
                break;
            }
            if depth >= self.config.max_depth {
                continue;
            }

            let next_depth = depth + 1;

            // Forward edges: nodes this node links to
            if let Some(node) = index.get(&current) {
                for link_target in &node.outgoing_links {
                    if visited.len() >= self.config.max_walk_nodes {
                        break;
                    }
                    if let Some(resolved) = index.resolve(link_target) {
                        if !visited.contains_key(&resolved) {
                            visited.insert(resolved.clone(), next_depth);
                            queue.push_back((resolved, next_depth));
                        }
                    }
                }
            }

            // Backward edges: nodes that link to this node
            for backlink in index.backlinks(&current) {
                if visited.len() >= self.config.max_walk_nodes {
                    break;
                }
                if !visited.contains_key(&backlink) {
                    visited.insert(backlink.clone(), next_depth);
                    queue.push_back((backlink, next_depth));
                }
            }
        }

        let mut result: Vec<(PathBuf, usize)> = visited.into_iter().collect();
        result.sort_by_key(|(_, d)| *d);
        result
    }
}
