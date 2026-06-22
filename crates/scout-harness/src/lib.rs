//! Scout Harness — single-handle API for integrating ambient recall into any agent harness.
//!
//! ```no_run
//! use scout_harness::RecallHandle;
//! use std::path::PathBuf;
//!
//! let handle = RecallHandle::new(PathBuf::from("/path/to/markdown"));
//! let result = handle.recall("What do I know about deployment?").unwrap();
//! println!("Found {} relevant notes", result.nodes.len());
//!
//! // After the agent answers, persist the exchange:
//! handle.writeback("What do I know about deployment?", "Based on your notes...");
//! ```

use std::path::PathBuf;

use scout_core::crawl::Crawler;
use scout_core::recall::Pipeline;
use scout_core::persist::WriteBack;
use scout_core::ScoutConfig;

/// A ranked node returned from a recall query.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RecallNode {
    /// Absolute path to the source markdown file.
    pub path: PathBuf,
    /// Display title of the node.
    pub title: String,
    /// Relevance score (0.0–1.0).
    pub score: f64,
    /// Graph walk depth from seed (0 = seed, 1 = direct neighbor, etc.).
    pub depth: usize,
    /// Full body content of the node.
    pub body: String,
}

/// The result of a recall query.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RecallResult {
    /// The original query text.
    pub query: String,
    /// Ranked nodes that fit within the token budget.
    pub nodes: Vec<RecallNode>,
    /// Total character count of all node bodies.
    pub total_chars: usize,
}

impl RecallResult {
    /// Format the result as a context block for prompt injection (human-readable).
    pub fn context_text(&self) -> String {
        let mut out = String::new();
        out.push_str("--- SCOUT RECALL ---\n");
        for node in &self.nodes {
            out.push_str(&format!(
                "\n## {} (score: {:.2}, depth: {})\nSource: {}\n\n{}\n---\n",
                node.title, node.score, node.depth, node.path.display(), node.body
            ));
        }
        out.push_str("--- END RECALL ---\n");
        out
    }
}

/// Statistics about the current index.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct IndexStats {
    /// Number of nodes in the index.
    pub node_count: usize,
    /// Number of edges (wikilinks) in the graph.
    pub edge_count: usize,
    /// Path to the on-disk cache file (if any).
    pub cache_path: PathBuf,
}

/// Single handle for Scout ambient recall.
///
/// Cheap to create (loads cached index or builds fresh). Holds no network
/// connections. Safe to share across threads (`Send + Sync`).
#[derive(Clone)]
pub struct RecallHandle {
    config: ScoutConfig,
}

impl RecallHandle {
    /// Create a new handle pointing at a markdown root directory.
    ///
    /// Loads a cached index if available, otherwise triggers a full crawl.
    pub fn new(root: PathBuf) -> Self {
        let config = ScoutConfig::new(root);
        Self { config }
    }

    /// Create a handle with a custom token budget (character count).
    pub fn with_budget(root: PathBuf, budget: usize) -> Self {
        let config = ScoutConfig::new(root).with_budget(budget);
        Self { config }
    }

    /// Run ambient recall against the query.
    ///
    /// Returns ranked nodes grounded in the wikilink graph walk,
    /// bounded by the configured token budget.
    pub fn recall(&self, query: &str) -> anyhow::Result<RecallResult> {
        let crawler = Crawler::new(self.config.clone());
        let index = crawler.load_or_build()?;

        let pipeline = Pipeline::new(self.config.clone());
        let payload = pipeline.run(&index, query)?;

        let nodes = payload
            .ranked
            .iter()
            .map(|n| RecallNode {
                path: n.path.clone(),
                title: n.title.clone(),
                score: n.score,
                depth: n.depth,
                body: n.body.clone(),
            })
            .collect();

        Ok(RecallResult {
            query: payload.query.clone(),
            nodes,
            total_chars: payload.total_text_len(),
        })
    }

    /// Persist a query+answer exchange into the memory root.
    ///
    /// Writes a dated, wikilinked markdown record so future recalls
    /// can reach this exchange. Returns the path of the written file.
    pub fn writeback(&self, query: &str, answer: &str) -> anyhow::Result<PathBuf> {
        let wb = WriteBack::new(self.config.root.clone());
        wb.write_exchange(query, answer, &[])
    }

    /// Return statistics about the current index.
    pub fn status(&self) -> anyhow::Result<IndexStats> {
        let crawler = Crawler::new(self.config.clone());
        let index = crawler.load_or_build()?;
        Ok(IndexStats {
            node_count: index.len(),
            edge_count: index.edge_count(),
            cache_path: self.config.cache_path(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn make_test_corpus(dir: &TempDir) {
        let root = dir.path();
        fs::write(
            root.join("Architecture.md"),
            "# Architecture\n\nThis project uses [[Deployment]] and [[Design]] patterns.\n",
        )
        .unwrap();
        fs::write(
            root.join("Deployment.md"),
            "# Deployment\n\nDeployed via [[Docker]] on cloud instances.\n",
        )
        .unwrap();
        fs::write(
            root.join("Design.md"),
            "# Design\n\nThe [[Architecture]] follows clean separation.\n",
        )
        .unwrap();
    }

    #[test]
    fn test_recall_basic() {
        let dir = TempDir::new().unwrap();
        make_test_corpus(&dir);

        let handle = RecallHandle::new(dir.path().to_path_buf());
        let result = handle.recall("Architecture").unwrap();

        assert!(!result.nodes.is_empty());
        // Should find Architecture as a seed
        let titles: Vec<&str> = result.nodes.iter().map(|n| n.title.as_str()).collect();
        assert!(titles.iter().any(|t| t.to_lowercase().contains("architecture")));
    }

    #[test]
    fn test_writeback_then_recall() {
        let dir = TempDir::new().unwrap();
        make_test_corpus(&dir);

        let handle = RecallHandle::new(dir.path().to_path_buf());

        // Write back an exchange
        let path = handle
            .writeback("What is the deployment strategy?", "Docker on cloud")
            .unwrap();
        assert!(path.exists());

        // Create a new handle to pick up the writeback file (it wasn't in the original index)
        // Use the full query as recall — the writeback title is the query itself
        let handle2 = RecallHandle::new(dir.path().to_path_buf());
        let result = handle2.recall("What is the deployment strategy?").unwrap();
        let found = result
            .nodes
            .iter()
            .any(|n| n.path.to_string_lossy().contains("what-is-the-deployment-strategy"));
        assert!(found, "Writeback node should be reachable from recall after re-index");
    }

    #[test]
    fn test_status() {
        let dir = TempDir::new().unwrap();
        make_test_corpus(&dir);

        let handle = RecallHandle::new(dir.path().to_path_buf());
        let stats = handle.status().unwrap();

        assert_eq!(stats.node_count, 3);
        assert!(stats.edge_count > 0);
    }

    #[test]
    fn test_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<RecallHandle>();
        assert_send_sync::<RecallResult>();
        assert_send_sync::<IndexStats>();
    }
}
