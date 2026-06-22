//! Scout configuration.

use serde::{Serialize, Deserialize};
use std::path::PathBuf;

/// Which dispatch implementation to use.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum DispatchType {
    /// Local/offline dispatch (no network).
    Local,
    /// Qwen Cloud via a reasoning service.
    Qwen {
        /// URL of the reasoning service (e.g. http://localhost:8080).
        service_url: String,
    },
}

impl std::fmt::Display for DispatchType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DispatchType::Local => write!(f, "local"),
            DispatchType::Qwen { service_url } => {
                write!(f, "qwen ({})", service_url)
            }
        }
    }
}

/// Configuration for a Scout instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoutConfig {
    /// Root directory of the markdown corpus.
    pub root: PathBuf,
    /// Token budget (tokens) for recall assembly.
    /// Each token ≈ 4 characters (chars/4 estimate).
    /// Default: 2000 tokens (~8000 chars).
    pub budget: usize,
    /// Maximum graph walk depth.
    pub max_depth: usize,
    /// Maximum number of nodes to visit during walk.
    /// Limits recall time on large corpora. Default: 500.
    pub max_walk_nodes: usize,
    /// Decay factor per hop in cascade scoring.
    pub decay: f64,
    /// Glob patterns to ignore (in addition to .gitignore).
    pub ignore_patterns: Vec<String>,
    /// Which dispatch implementation to use.
    pub dispatch: DispatchType,

    // --- Importance ranking (CHANGE 1) ---
    /// Half-life for recency decay in days. Notes older than this lose weight.
    /// Default: 30 days. Set to 0 to disable recency weighting.
    pub recency_half_life_days: f64,
    /// Minimum recency weight floor (0.0..1.0). Very old notes never go below this.
    /// Default: 0.25.
    pub recency_floor: f64,
}

impl ScoutConfig {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            budget: 2000, // 2000 tokens ≈ 8000 chars via chars/4
            max_depth: 2,
            max_walk_nodes: 500,
            decay: 0.5,
            ignore_patterns: default_ignore_patterns(),
            dispatch: DispatchType::Local,
            recency_half_life_days: 30.0,
            recency_floor: 0.25,
        }
    }

    pub fn with_budget(mut self, budget: usize) -> Self {
        self.budget = budget;
        self
    }

    pub fn with_max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth;
        self
    }

    pub fn with_max_walk_nodes(mut self, max: usize) -> Self {
        self.max_walk_nodes = max;
        self
    }

    pub fn with_dispatch(mut self, dispatch: DispatchType) -> Self {
        self.dispatch = dispatch;
        self
    }

    pub fn with_recency_half_life(mut self, days: f64) -> Self {
        self.recency_half_life_days = days;
        self
    }

    pub fn with_recency_floor(mut self, floor: f64) -> Self {
        self.recency_floor = floor;
        self
    }

    /// Path to the index cache file.
    pub fn cache_path(&self) -> PathBuf {
        self.root.join(".scout").join("index.bin")
    }

    /// Path to the write-back directory.
    pub fn writeback_path(&self) -> PathBuf {
        self.root.join("Scout")
    }
}

fn default_ignore_patterns() -> Vec<String> {
    vec![
        ".git".to_string(),
        ".obsidian".to_string(),
        ".trash".to_string(),
        ".scout".to_string(),
        "node_modules".to_string(),
        ".cache".to_string(),
    ]
}
