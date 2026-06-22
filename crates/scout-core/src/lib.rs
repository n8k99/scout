//! Scout Core — local-first memory agent engine.
//!
//! Crawl a directory of markdown, build a [[wikilink]] graph,
//! recall relevant context by graph walk under a token budget.

pub mod types;
pub mod crawl;
pub mod recall;
pub mod persist;
pub mod dispatch;
pub mod config;
pub mod ingest;
pub mod watch;

pub use types::*;
pub use config::{ScoutConfig, DispatchType};
