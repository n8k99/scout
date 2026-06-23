//! Recall pipeline: parser → walker → cascade → ranker → assembler.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::SystemTime;

use chrono::{Datelike, Duration, Local, NaiveDate};
use regex::Regex;

use crate::config::ScoutConfig;
use crate::types::{Index, Payload, RankedNode, SeedMatch, TokenBudget};
use anyhow::Result;
use rayon::prelude::*;

/// Cached regex for extracting [[wikilink]] targets from queries.
fn wikilink_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[\[([^\]]+)\]\]").unwrap())
}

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
        // Wikilink seed nodes get a direct-reference multiplier so explicitly-targeted
        // nodes outrank high-backlink neighbors (CHANGE 7).
        let wikilink_seed_bonus = 1000.0;
        let mut scores: HashMap<PathBuf, (f64, usize, f64)> = HashMap::new();
        // (score, depth, seed_confidence)

        for (path, depth, seed_confidence) in &walked {
            let signal_strength = seed_confidence_to_signal(*seed_confidence);
            let backlink_mass = index.backlinks(path).len() as f64 + 1.0;
            let recency_weight = self.recency_weight_for(path);
            let depth_dampener = self.config.decay.powi(*depth as i32);
            // Direct wikilink seeds (confidence > 1.0 = explicit [[wikilink]]) get the bonus
            let is_wikilink_seed = *seed_confidence > 1.0 && *depth == 0;
            let seed_bonus = if is_wikilink_seed { wikilink_seed_bonus } else { 1.0 };

            let score = signal_strength * backlink_mass * recency_weight * depth_dampener * seed_bonus;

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

        // CHANGE 8: Wikilink-directed recall — the explicitly-targeted node(s)
        // from a [[wikilink]] query are ALWAYS included first (body truncated if
        // needed to fit budget), then remaining budget fills with neighbors.
        let wikilink_seeds: HashSet<PathBuf> = walked.iter()
            .filter(|(_, depth, conf)| *conf > 1.0 && *depth == 0)
            .map(|(p, _, _)| p.clone())
            .collect();

        // Parallel body loading
        let bodies: HashMap<PathBuf, Option<String>> = candidates.par_iter()
            .map(|(path, _, _)| {
                let body = index.get(path)
                    .and_then(|n| n.load_body());
                (path.clone(), body)
            })
            .collect();

        let mut current_len = 0;
        let mut ranked_nodes = Vec::new();
        let mut wikilink_count = 0;

        // First pass: always include wikilink seed nodes (truncate body to fit budget)
        for (path, score, depth) in &candidates {
            if !wikilink_seeds.contains(path) {
                continue;
            }
            if let Some(Some(body)) = bodies.get(path) {
                let title = index.get(path)
                    .map(|n| if n.title.is_empty() {
                        crate::crawl::filename_title(&n.path)
                    } else {
                        n.title.clone()
                    })
                    .unwrap_or_else(|| crate::crawl::filename_title(path));

                if budget.fits(current_len, body.len()) {
                    // Fits entirely
                    current_len += body.len();
                    ranked_nodes.push(RankedNode {
                        path: path.clone(),
                        score: *score,
                        depth: *depth,
                        title,
                        body: body.clone(),
                    });
                } else {
                    // Truncate body to fit remaining budget
                    let remaining = self.config.budget - TokenBudget::chars_to_tokens(current_len) * 4;
                    if remaining > 0 {
                        let truncated = truncate_to_budget(body, remaining);
                        current_len += truncated.len();
                        ranked_nodes.push(RankedNode {
                            path: path.clone(),
                            score: *score,
                            depth: *depth,
                            title,
                            body: truncated,
                        });
                    } else {
                        // Budget already exhausted — still include with empty body
                        ranked_nodes.push(RankedNode {
                            path: path.clone(),
                            score: *score,
                            depth: *depth,
                            title,
                            body: String::new(),
                        });
                    }
                }
                wikilink_count += 1;
            }
        }

        // Second pass: backfill remaining budget with neighbors (CHANGE 4)
        for (path, score, depth) in candidates {
            if wikilink_seeds.contains(&path) {
                continue; // Already included
            }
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
                // Continue scanning for smaller nodes (CHANGE 4 backfill)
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

        // CHANGE 7: Extract explicit [[wikilink]] targets FIRST — highest confidence.
        // A wikilink in the query is a direct pointer to a specific node, stronger
        // than a title substring match.
        for cap in wikilink_re().captures_iter(query) {
            let link_target = cap.get(1).unwrap().as_str().trim();
            if link_target.is_empty() {
                continue;
            }
            // Handle pipe syntax: [[target|display]]
            let clean_target = if let Some((t, _)) = link_target.split_once('|') {
                t.trim()
            } else {
                link_target
            };
            // Try to resolve the wikilink target — exact match for explicit pointers,
            // then falls back to "contains" match (title substring) if no exact hit.
            if let Some(resolved) = index.resolve_exact(clean_target) {
                if seen.insert(resolved.clone()) {
                    seeds.push(SeedMatch {
                        path: resolved,
                        confidence: 1.2, // Explicit pointer — strongest signal
                    });
                }
            } else {
                // Fallback: find nodes whose title contains the wikilink text
                // (e.g. [[Orbis]] → "Religions of Orbis" — word boundary match ✓)
                //      [[The World]] → "the world rises" — substring only, not standalone ✗
                let query_lower = clean_target.to_lowercase();
                for node in index.nodes() {
                    let title_lower = node.title.to_lowercase();
                    if !query_lower.is_empty()
                        && title_lower.contains_word(&query_lower)
                    {
                        if seen.insert(node.path.clone()) {
                            seeds.push(SeedMatch {
                                path: node.path.clone(),
                                confidence: 1.05, // Wikilink fallback — above title match (1.0)
                            });
                        }
                    }
                }
                // Also check inverse links as last resort (no title matched)
                if seen.is_empty() {
                    for path in index.find_nodes_with_link(clean_target) {
                        if seen.insert(path.clone()) {
                            seeds.push(SeedMatch {
                                path,
                                confidence: 0.5,
                            });
                        }
                    }
                }
            }
        }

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

        // CHANGE 3: Temporal query handling — detect time phrases and seed dated notes.
        if let Some(window) = detect_temporal_window(query) {
            for node in index.nodes() {
                if let Some(node_date) = extract_date_from_node(node) {
                    if node_date >= window.start && node_date <= window.end {
                        if seen.insert(node.path.clone()) {
                            seeds.push(SeedMatch {
                                path: node.path.clone(),
                                confidence: 0.6, // Moderate confidence for date matches
                            });
                        }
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

/// CHANGE 3: Temporal window for date-based query filtering.
struct TemporalWindow {
    start: NaiveDate,
    end: NaiveDate,
}

/// Detect a temporal phrase in the query and return the corresponding date window.
/// Phrase-table based — no NLP, no model.
fn detect_temporal_window(query: &str) -> Option<TemporalWindow> {
    let lower = query.to_lowercase();
    let today = Local::now().date_naive();

    if lower.contains("yesterday") {
        let d = today - Duration::days(1);
        return Some(TemporalWindow { start: d, end: d });
    }
    if lower.contains("today") {
        return Some(TemporalWindow { start: today, end: today });
    }
    if lower.contains("this week") {
        let start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        return Some(TemporalWindow { start, end: today });
    }
    if lower.contains("last week") {
        let this_week_start = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        let last_week_end = this_week_start - Duration::days(1);
        let last_week_start = last_week_end - Duration::days(6);
        return Some(TemporalWindow { start: last_week_start, end: last_week_end });
    }
    if lower.contains("this month") {
        let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1)?;
        return Some(TemporalWindow { start, end: today });
    }

    // "a couple of days ago", "two days ago", "2 days ago", "three days ago", "3 days ago"
    if let Some(days) = extract_days_ago(&lower) {
        let d = today - Duration::days(days);
        return Some(TemporalWindow { start: d, end: d });
    }

    None
}

/// Extract a number of days from phrases like "X days ago" or "a couple of days ago".
fn extract_days_ago(query: &str) -> Option<i64> {
    if query.contains("a couple of days ago") || query.contains("couple days ago") {
        return Some(2);
    }

    // Match patterns like "2 days ago", "3 day ago", "ten days ago"
    let number_words = [
        ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5),
        ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9), ("ten", 10),
    ];
    for (word, days) in &number_words {
        if query.contains(&format!("{} days ago", word)) || query.contains(&format!("{} day ago", word)) {
            return Some(*days);
        }
    }

    // Try to extract a digit
    for token in query.split_whitespace() {
        if let Ok(n) = token.parse::<i64>() {
            // Check if this number is followed by "day/days ago"
            if query.contains(&format!("{} day", n)) || query.contains(&format!("{} days", n)) {
                if query.contains("ago") {
                    return Some(n);
                }
            }
        }
    }

    None
}

/// Extract a date from a node's filename (YYYY-MM-DD prefix) or frontmatter date field.
fn extract_date_from_node(node: &crate::types::Node) -> Option<NaiveDate> {
    // Try filename first: "2026-06-20 - meeting notes.md"
    if let Some(stem) = node.path.file_stem() {
        let stem = stem.to_string_lossy();
        // Try to extract YYYY-MM-DD from the beginning of the filename
        if stem.len() >= 10 {
            let prefix = &stem[..10];
            if let Ok(date) = NaiveDate::parse_from_str(prefix, "%Y-%m-%d") {
                return Some(date);
            }
        }
    }

    // Try frontmatter date field from body
    if let Some(body) = node.load_body() {
        for line in body.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("date:") {
                let date_str = trimmed.strip_prefix("date:")?.trim().trim_matches('"');
                // Try ISO format first (2026-06-20T10:00:00Z or 2026-06-20)
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(date_str) {
                    return Some(dt.date_naive());
                }
                // Try simple date format
                if let Ok(date) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
                    return Some(date);
                }
            }
        }
    }

    None
}

/// Map seed confidence to a signal strength band (1..=5).
/// Stronger seed matches produce higher signal, amplifying the importance score.
/// Explicit [[wikilink]] pointers get the top band.
fn seed_confidence_to_signal(confidence: f64) -> f64 {
    if confidence >= 1.1 {
        5.0 // Explicit [[wikilink]] — strongest signal
    } else if confidence >= 0.9 {
        4.0 // Title match — very strong
    } else if confidence >= 0.7 {
        3.0 // Resolved link — strong
    } else if confidence >= 0.4 {
        2.0 // Inverse link match — moderate
    } else {
        1.0 // Fallback — weak
    }
}

/// Word-boundary substring match. Returns true if `word` appears as a
/// whole word or phrase in `self`, bounded by non-alphanumeric chars.
trait ContainsWord {
    fn contains_word(&self, word: &str) -> bool;
}

impl ContainsWord for str {
    fn contains_word(&self, word: &str) -> bool {
        if word.is_empty() {
            return false;
        }
        // Check if the word appears bounded by non-alnum chars or at string edges
        if let Some(pos) = self.find(word) {
            let before_ok = pos == 0 || !self.as_bytes()[pos - 1].is_ascii_alphanumeric();
            let after_pos = pos + word.len();
            let after_ok = after_pos >= self.len()
                || !self.as_bytes()[after_pos].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
        }
        false
    }
}

/// Truncate body text to fit within a character budget.
/// Tries to break at a paragraph boundary first, then sentence, then word.
fn truncate_to_budget(body: &str, max_chars: usize) -> String {
    if body.len() <= max_chars {
        return body.to_string();
    }

    // Try to find a clean break point
    let truncate_at = body
        // Paragraph boundary (double newline)
        .match_indices("\n\n")
        .map(|(i, _)| i)
        .take_while(|&i| i < max_chars)
        .last()
        // Sentence boundary (. followed by space)
        .or_else(|| {
            body.match_indices(". ")
                .map(|(i, _)| i + 2)
                .take_while(|&i| i < max_chars)
                .last()
        })
        // Word boundary (space)
        .or_else(|| {
            body[..max_chars]
                .rfind(' ')
                .filter(|&i| i > max_chars / 2)
        })
        .unwrap_or(max_chars);

    let truncated = body[..truncate_at].to_string();
    format!("{}\n\n[... truncated to fit context window ...]", truncated)
}
