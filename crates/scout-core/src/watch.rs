//! Filesystem watch loop — incrementally updates the index on file changes.

use crate::config::ScoutConfig;
use crate::crawl::Crawler;
use crate::types::Index;
use anyhow::Result;
use notify::{Event, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

/// Directories and names to always skip when watching.
const ALWAYS_SKIP: &[&str] = &[
    "node_modules", "target", "dist", "build", "__pycache__",
    ".venv", "venv", ".next", ".nuxt", ".parcel-cache", ".turbo", ".swc",
    ".git", ".dolt", "dolt-db", "doltgres-data",
    ".obsidian", ".trash", ".scout", ".cache",
];

/// Debounce window for coalescing rapid filesystem events.
const DEBOUNCE_INTERVAL: Duration = Duration::from_millis(500);

/// How many changes between automatic cache saves.
const SAVE_INTERVAL: usize = 10;

/// Result of processing a batch of filesystem events.
pub enum Change {
    Added(PathBuf),
    Updated(PathBuf),
    Removed(PathBuf),
}

/// Watch loop that incrementally updates the index as files change.
pub struct WatchLoop {
    index: Index,
    config: ScoutConfig,
    crawler: Crawler,
}

impl WatchLoop {
    pub fn new(index: Index, config: ScoutConfig) -> Self {
        let crawler = Crawler::new(config.clone());
        Self { index, config, crawler }
    }

    /// Start watching the markdown root for changes.
    /// Returns a `StopHandle` — call `stop()` on it to shut down and get the final index.
    pub fn start(&mut self) -> Result<StopHandle> {
        let root = self.config.root.clone();
        println!("watching {} (debounce: {:?})", root.display(), DEBOUNCE_INTERVAL);

        let (tx, rx) = channel();
        let mut watcher = notify::recommended_watcher(tx)?;
        watcher.watch(&root, RecursiveMode::Recursive)?;

        // Move index + config into the processing loop
        let index = std::mem::replace(&mut self.index, Index::new());
        let config = self.config.clone();
        let crawler = self.crawler.clone();

        let signal = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut handle = StopHandle::new(signal.clone());

        let thread_handle = std::thread::spawn(move || {
            watch_loop(index, config, crawler, rx, watcher, signal)
        });
        handle.set_join(thread_handle);

        Ok(handle)
    }

    /// Consume the loop and get the final index back.
    /// Call this after the stop signal has been sent.
    pub fn into_index(self) -> Index {
        self.index
    }
}

/// A handle to stop the watch loop and retrieve the final index.
pub struct StopHandle {
    pub(crate) signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
    join: Option<std::thread::JoinHandle<Index>>,
}

impl StopHandle {
    fn new(signal: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Self {
        Self {
            signal,
            join: None,
        }
    }

    /// Set the join handle after the thread is spawned.
    pub(crate) fn set_join(&mut self, handle: std::thread::JoinHandle<Index>) {
        self.join = Some(handle);
    }

    /// Signal the watch loop to stop and return the final index.
    /// Blocks until the watch thread finishes and saves the cache.
    pub fn stop(&mut self) -> Index {
        self.signal.store(true, std::sync::atomic::Ordering::SeqCst);
        self.join
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or_else(Index::new)
    }

    /// Check if the watch loop is still running.
    pub fn is_running(&self) -> bool {
        !self.signal.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Internal: check if a path should be skipped.
fn should_skip(path: &Path) -> bool {
    path.components().any(|c| {
        if let std::path::Component::Normal(name) = c {
            if let Some(s) = name.to_str() {
                return ALWAYS_SKIP.contains(&s);
            }
        }
        false
    })
}

/// Check if a path is a markdown file.
fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e == "md" || e == "markdown")
        .unwrap_or(false)
}

/// Classify a coalesced set of events for a single path.
fn classify(events: &[Event]) -> Option<&'static str> {
    use notify::EventKind;
    let mut has_create = false;
    let mut has_modify = false;
    let mut has_remove = false;

    for event in events {
        match event.kind {
            EventKind::Create(_) => has_create = true,
            EventKind::Modify(_) => has_modify = true,
            EventKind::Remove(_) => has_remove = true,
            _ => {}
        }
    }

    if has_remove && has_create {
        // Rename case: removed then created
        Some("modify")
    } else if has_create && has_modify {
        // Created then immediately written
        Some("modify")
    } else if has_create {
        Some("create")
    } else if has_modify {
        Some("modify")
    } else if has_remove {
        Some("remove")
    } else {
        None
    }
}

/// The actual watch loop — runs in a separate thread.
fn watch_loop(
    mut index: Index,
    _config: ScoutConfig,
    crawler: Crawler,
    rx: std::sync::mpsc::Receiver<Result<Event, notify::Error>>,
    _watcher: impl Watcher,
    stop_signal: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Index {
    let mut buffer: HashMap<PathBuf, Vec<Event>> = HashMap::new();
    let mut change_count = 0usize;

    loop {
        // Check stop signal
        if stop_signal.load(std::sync::atomic::Ordering::SeqCst) {
            break;
        }

        // Collect events with debounce timeout
        match rx.recv_timeout(DEBOUNCE_INTERVAL) {
            Ok(Ok(event)) => {
                for path in &event.paths {
                    if should_skip(path) || !is_markdown(path) {
                        continue;
                    }
                    buffer.entry(path.clone()).or_default().push(event.clone());
                }
            }
            Ok(Err(e)) => {
                eprintln!("watch error: {}", e);
            }
            Err(_) => {
                // Timeout — process buffered events
                if buffer.is_empty() {
                    continue;
                }

                let events_to_process: HashMap<PathBuf, Vec<Event>> =
                    std::mem::take(&mut buffer);

                for (path, events) in events_to_process {
                    let action = match classify(&events) {
                        Some(a) => a,
                        None => continue,
                    };

                    match action {
                        "create" | "modify" => {
                            // Read file content and update index
                            match std::fs::read_to_string(&path) {
                                Ok(content) => {
                                    let resolution: HashMap<String, PathBuf> = index
                                        .nodes()
                                        .flat_map(|n| {
                                            let mut entries = Vec::new();
                                            let title_key = n.title.to_lowercase();
                                            if !title_key.is_empty() {
                                                entries.push((title_key, n.path.clone()));
                                            }
                                            let id_key = n.id();
                                            if !id_key.is_empty() {
                                                entries.push((id_key, n.path.clone()));
                                            }
                                            entries
                                        })
                                        .collect();

                                    index.update_file(&path, &content, &resolution);
                                    println!("~ updated {}", path.display());
                                    change_count += 1;
                                }
                                Err(e) => {
                                    eprintln!("failed to read {}: {}", path.display(), e);
                                }
                            }
                        }
                        "remove" => {
                            index.deindex_file(&path);
                            println!("- removed {}", path.display());
                            change_count += 1;
                        }
                        _ => {}
                    }

                    // Periodic cache save
                    if change_count > 0 && change_count % SAVE_INTERVAL == 0 {
                        if let Err(e) = crawler.save_cache(&index) {
                            eprintln!("failed to save cache: {}", e);
                        } else {
                            println!("  (auto-saved: {} nodes, {} edges)", index.len(), index.edge_count());
                        }
                    }
                }
            }
        }
    }

    // Final cache save before exit
    if let Err(e) = crawler.save_cache(&index) {
        eprintln!("failed to save cache on shutdown: {}", e);
    } else {
        println!("saved index: {} nodes, {} edges", index.len(), index.edge_count());
    }

    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Node;

    #[test]
    fn test_classify_create() {
        use notify::EventKind;
        let events = vec![Event {
            kind: EventKind::Create(notify::event::CreateKind::File),
            paths: vec![PathBuf::from("test.md")],
            attrs: Default::default(),
        }];
        assert_eq!(classify(&events), Some("create"));
    }

    #[test]
    fn test_classify_modify() {
        use notify::EventKind;
        let events = vec![
            Event {
                kind: EventKind::Create(notify::event::CreateKind::File),
                paths: vec![PathBuf::from("test.md")],
                attrs: Default::default(),
            },
            Event {
                kind: EventKind::Modify(notify::event::ModifyKind::Data(notify::event::DataChange::Any)),
                paths: vec![PathBuf::from("test.md")],
                attrs: Default::default(),
            },
        ];
        assert_eq!(classify(&events), Some("modify"));
    }

    #[test]
    fn test_classify_remove() {
        use notify::EventKind;
        let events = vec![Event {
            kind: EventKind::Remove(notify::event::RemoveKind::File),
            paths: vec![PathBuf::from("test.md")],
            attrs: Default::default(),
        }];
        assert_eq!(classify(&events), Some("remove"));
    }

    #[test]
    fn test_classify_rename() {
        use notify::EventKind;
        let events = vec![
            Event {
                kind: EventKind::Remove(notify::event::RemoveKind::File),
                paths: vec![PathBuf::from("test.md")],
                attrs: Default::default(),
            },
            Event {
                kind: EventKind::Create(notify::event::CreateKind::File),
                paths: vec![PathBuf::from("test.md")],
                attrs: Default::default(),
            },
        ];
        assert_eq!(classify(&events), Some("modify"));
    }

    #[test]
    fn test_should_skip() {
        assert!(should_skip(Path::new("/home/.scout/index.bin")));
        assert!(should_skip(Path::new("/home/project/node_modules/pkg/readme.md")));
        assert!(should_skip(Path::new("/home/project/.git/COMMIT_EDITMSG")));
        assert!(!should_skip(Path::new("/home/notes/meeting.md")));
    }

    #[test]
    fn test_is_markdown() {
        assert!(is_markdown(Path::new("test.md")));
        assert!(is_markdown(Path::new("test.markdown")));
        assert!(!is_markdown(Path::new("test.txt")));
        assert!(!is_markdown(Path::new("test")));
    }

    #[test]
    fn test_update_file_adds_node() {
        let mut index = Index::new();
        let path = PathBuf::from("/tmp/test-note.md");
        let content = "---\ntitle: Test Note\n---\n\nHello [[World]].\n";
        let resolution = HashMap::new();

        index.update_file(&path, content, &resolution);

        assert!(index.contains(&path));
        let node = index.get(&path).unwrap();
        assert_eq!(node.title, "Test Note");
        assert_eq!(node.outgoing_links, vec!["World"]);
    }

    #[test]
    fn test_deindex_file_removes_node() {
        let mut index = Index::new();
        let path = PathBuf::from("/tmp/test-note.md");
        index.add_node(Node::new(path.clone(), "Test".to_string(), vec![]));

        assert!(index.contains(&path));
        index.deindex_file(&path);
        assert!(!index.contains(&path));
    }

    #[test]
    fn test_deindex_file_removes_edges() {
        use crate::types::Edge;

        let mut index = Index::new();
        let a = PathBuf::from("/tmp/a.md");
        let b = PathBuf::from("/tmp/b.md");

        index.add_node(Node::new(a.clone(), "A".to_string(), vec!["B".to_string()]));
        index.add_node(Node::new(b.clone(), "B".to_string(), vec![]));
        index.add_edge(Edge::new(a.clone(), b.clone()));

        assert_eq!(index.edge_count(), 1);
        index.deindex_file(&a);
        assert_eq!(index.edge_count(), 0);
    }

    #[test]
    fn test_update_then_deindex_roundtrip() {
        let mut index = Index::new();
        let path = PathBuf::from("/tmp/roundtrip.md");
        let content = "---\ntitle: Roundtrip\n---\n\nBody text.\n";
        let resolution = HashMap::new();

        index.update_file(&path, content, &resolution);
        assert!(index.contains(&path));

        index.deindex_file(&path);
        assert!(!index.contains(&path));
        assert!(index.resolution().is_empty() || !index.resolution().values().any(|v| v == &path));
    }
}
