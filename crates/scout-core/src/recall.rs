//! Recall pipeline: parser → walker → cascade → ranker → assembler.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::SystemTime;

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

        // Score by IMPORTANCE: signal_strength × backlink_mass × recency × decay^depth
        let mut scores: HashMap<PathBuf, (f64, usize, f64)> = HashMap::new();
        // (score, depth, seed_confidence)

        for (path, depth, seed_confidence) in &walked {
            let signal_strength = seed_confidence_to_signal(*seed_confidence);
            let backlink_mass = index.backlinks(path).len() as f64 + 1.0;
            let recency_weight = self.recency_weight_for(path);
            let depth_dampener = self.config.decay.powi(*depth as i32);

            let score = signal_strength * backlink_mass * recency_weight * depth_dampener;

            scores
                .entry(path.clone())
                .and_modify(|(existing_score, existing_depth, existing_conf)| {
                    if score > *existing_score {
                        *existing_score = score;
                        *existing_depth = *depth;
                        *existing_conf = *seed_confidence;
                    }
                })
                .or_insert((score, *depth, *seed_confidence));
        }

        let mut sorted: Vec<(PathBuf, f64, usize)> = scores
            .into_iter()
            .map(|(p, (s, d, _))| (p, s, d))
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

        // Assemble ranked nodes within budget — backfill: skip over-budget nodes
        // but keep scanning so smaller lower-ranked notes can fill the gap (CHANGE 4).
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
                // CHANGE 4: don't break — continue scanning for smaller nodes
            }
        }

        Ok(Payload::new(ranked_nodes, query.to_string()))
    }

    /// Compute the recency weight for a file based on its mtime.
    /// Newer files get weight 1.0; older files decay toward recency_floor.
    fn recency_weight_for(&self, path: &PathBuf) -> f64 {
        if self.config.recency_half_life_days <= 0.0 {
            return 1.0;
        }

        let mtime = match std::fs::metadata(path).and_then(|m| m.modified()) {
            Ok(t) => t,
            Err(_) => return 1.0, // If we can't read mtime, assume recent
        };

        let now = SystemTime::now();
        let age_secs = now.duration_since(mtime).unwrap_or_default().as_secs_f64();
        let age_days = age_secs / 86400.0;

        // Exponential decay: weight = floor + (1 - floor) * 0.5^(age / half_life)
        let half_life = self.config.recency_half_life_days;
        let decay = 0.5_f64.powf(age_days / half_life);
        self.config.recency_floor + (1.0 - self.config.recency_floor) * decay
    }

    /// Parse a query string and find seed nodes in the index.
    fn parse_query(&self, index: &Index, query: &str) -> Vec<SeedMatch> {
        let mut seeds: Vec<SeedMatch> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();

        // Common English stopwords — skip these as seed terms to avoid
        // matching noise titles on a large heterogeneous corpus.
        const STOPWORDS: &[&str] = &[
            "a", "an", "the", "is", "it", "in", "on", "at", "to", "for",
            "of", "and", "or", "but", "not", "with", "from", "by", "this",
            "that", "what", "which", "who", "how", "when", "where", "why",
            "was", "were", "be", "been", "being", "have", "has", "had",
            "do", "does", "did", "will", "would", "could", "should", "may",
            "might", "shall", "can", "need", "dare", "ought", "used",
            "i", "me", "my", "we", "our", "you", "your", "he", "him",
            "his", "she", "her", "they", "them", "their", "its", "about",
            "so", "no", "yes", "if", "then", "than", "as", "up", "out",
            "just", "also", "very", "too", "only", "even", "all", "each",
            "every", "both", "few", "more", "most", "other", "some", "such",
            "into", "over", "after", "before", "between", "under", "again",
        ];

        fn is_stopword(word: &str) -> bool {
            STOPWORDS.iter().any(|&s| s == word)
        }

        // Try exact title matches — skip single-stopword or very-short titles
        // to prevent generic titles from becoming high-confidence seeds.
        for node in index.nodes() {
            let title_lower = node.title.to_lowercase();
            let query_lower = query.to_lowercase();

            if title_lower.len() < 3 || is_stopword(&title_lower) {
                continue;
            }

            if query_lower.contains(&title_lower) {
                if seen.insert(node.path.clone()) {
                    seeds.push(SeedMatch {
                        path: node.path.clone(),
                        confidence: 1.0,
                    });
                }
            }
        }

        // Try wikilink target matches — skip stopwords
        for word in query.split_whitespace() {
            let word_lower = word.to_lowercase();
            // Trim leading/trailing punctuation but keep internal hyphens/underscores
            // (wikilink targets commonly use them: e.g. "my-project", "user_name")
            let clean: String = word_lower
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
                .to_string();
            if clean.len() < 3 || is_stopword(&clean) {
                continue;
            }

            // Try resolution map first
            if let Some(resolved) = index.resolve(&clean) {
                if seen.insert(resolved.clone()) {
                    seeds.push(SeedMatch {
                        path: resolved,
                        confidence: 0.8,
                    });
                }
            } else {
                // Fallback: find nodes that have this word as an outgoing link
                // O(1) lookup via inverse link map
                for path in index.find_nodes_with_link(&clean) {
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
    /// Returns (path, depth, max_seed_confidence) so the ranker can compute
    /// importance scores using the signal strength of the seed that reached each node.
    fn walk(&self, index: &Index, seeds: &[SeedMatch]) -> Vec<(PathBuf, usize, f64)> {
        let mut visited: HashMap<PathBuf, (usize, f64)> = HashMap::new();
        let mut queue: VecDeque<(PathBuf, usize, f64)> = VecDeque::new();

        for seed in seeds {
            if visited.len() >= self.config.max_walk_nodes {
                break;
            }
            visited.insert(seed.path.clone(), (0, seed.confidence));
            queue.push_back((seed.path.clone(), 0, seed.confidence));
        }

        while let Some((current, depth, seed_conf)) = queue.pop_front() {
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
                            visited.insert(resolved.clone(), (next_depth, seed_conf));
                            queue.push_back((resolved, next_depth, seed_conf));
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
                    visited.insert(backlink.clone(), (next_depth, seed_conf));
                    queue.push_back((backlink, next_depth, seed_conf));
                }
            }
        }

        let mut result: Vec<(PathBuf, usize, f64)> = visited
            .into_iter()
            .map(|(p, (d, c))| (p, d, c))
            .collect();
        result.sort_by_key(|(_, d, _)| *d);
        result
    }
}

/// Map seed confidence to a signal strength band (1..=4).
/// Stronger seed matches produce higher signal, amplifying the importance score.
fn seed_confidence_to_signal(confidence: f64) -> f64 {
    if confidence >= 0.9 {
        4.0
    } else if confidence >= 0.7 {
        3.0
    } else if confidence >= 0.4 {
        2.0
    } else {
        1.0
    }
}
