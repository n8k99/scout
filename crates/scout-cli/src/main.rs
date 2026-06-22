use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use scout_core::{ScoutConfig, DispatchType, crawl::Crawler, recall::Pipeline, persist::WriteBack, dispatch::{LocalDispatch, QwenDispatch, Dispatch}, watch::WatchLoop};
use std::io::Read;
use std::path::PathBuf;
use std::fs;

#[derive(Clone, ValueEnum)]
enum DispatchArg {
    Local,
    Qwen,
}

/// Output format for recall results.
#[derive(Clone, ValueEnum, Default)]
enum OutputFormat {
    /// Human-readable output (default)
    #[default]
    Text,
    /// Machine-parseable JSON
    Json,
}

#[derive(Parser)]
#[command(name = "scout")]
#[command(about = "Local-first memory agent — point it at a folder of markdown")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Crawl a markdown directory and build the index
    Init {
        #[arg(short, long)]
        root: PathBuf,

        /// Skip cache, force full rebuild
        #[arg(long, default_value_t = false)]
        no_cache: bool,
    },
    /// Run recall against a query
    Recall {
        /// The query text
        query: String,

        /// Memory root directory
        #[arg(short, long)]
        root: PathBuf,

        /// Token budget (characters)
        #[arg(short, long, default_value_t = 4000)]
        budget: usize,

        /// Dispatch implementation to use
        #[arg(long, value_enum, default_value_t = DispatchArg::Local)]
        dispatch: DispatchArg,

        /// URL of the reasoning service (required when --dispatch qwen)
        #[arg(long)]
        service_url: Option<String>,

        /// Output format
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Show index statistics
    Status {
        /// Memory root directory
        #[arg(short, long)]
        root: PathBuf,
    },
    /// Ingest a conversation export
    Ingest {
        /// Path to conversation export file
        file: PathBuf,

        /// Memory root directory
        #[arg(short, long)]
        root: PathBuf,
    },
    /// Watch the markdown root for changes and update the index incrementally
    Watch {
        /// Memory root directory
        #[arg(short, long)]
        root: PathBuf,
    },
    /// Persist a query+answer exchange as a dated, wikilinked markdown record
    Writeback {
        /// The query/question
        #[arg(long)]
        query: String,

        /// The answer/response
        #[arg(long)]
        answer: String,

        /// Memory root directory
        #[arg(short, long)]
        root: PathBuf,
    },
    /// Qwen Code hook: read hook input JSON from stdin, recall, emit hook response JSON to stdout.
    /// Designed for UserPromptSubmit hook — handles the full protocol.
    Hook {
        /// Memory root directory for ambient recall
        #[arg(short, long)]
        root: PathBuf,

        /// Token budget (characters)
        #[arg(short, long, default_value_t = 4000)]
        budget: usize,
    },
}

fn make_config(root: PathBuf, budget: usize, dispatch: &DispatchArg, service_url: &Option<String>) -> ScoutConfig {
    let mut config = ScoutConfig::new(root).with_budget(budget);

    match dispatch {
        DispatchArg::Local => {
            config = config.with_dispatch(DispatchType::Local);
        }
        DispatchArg::Qwen => {
            let url = service_url
                .as_ref()
                .cloned()
                .or_else(|| std::env::var("SCOUT_SERVICE_URL").ok())
                .unwrap_or_else(|| "http://localhost:8080".to_string());
            config = config.with_dispatch(DispatchType::Qwen { service_url: url });
        }
    }

    config
}

fn make_dispatch(config: &ScoutConfig) -> Box<dyn Dispatch> {
    match &config.dispatch {
        DispatchType::Local => Box::new(LocalDispatch),
        DispatchType::Qwen { service_url } => {
            Box::new(QwenDispatch::new(service_url.clone()))
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { root, no_cache } => {
            let config = ScoutConfig::new(root.clone());
            let crawler = Crawler::new(config.clone());

            if !no_cache {
                if let Ok(index) = crawler.load_cache() {
                    println!("Loaded cached index: {} nodes, {} edges", index.len(), index.edge_count());
                    return Ok(());
                }
            }

            println!("Crawling {}...", root.display());
            let index = crawler.build()?;
            crawler.save_cache(&index)?;
            println!("Index built: {} nodes, {} edges", index.len(), index.edge_count());
        }
        Commands::Recall { query, root, budget, dispatch, service_url, format } => {
            let config = make_config(root.clone(), budget, &dispatch, &service_url);
            let crawler = Crawler::new(config.clone());
            let index = crawler.load_or_build()?;

            let pipeline = Pipeline::new(config.clone());
            let payload = pipeline.run(&index, &query)?;

            match format {
                OutputFormat::Json => {
                    let json_result = serde_json::json!({
                        "query": query,
                        "nodes": payload.ranked.iter().map(|n| {
                            serde_json::json!({
                                "path": n.path.to_string_lossy().to_string(),
                                "title": n.title,
                                "score": n.score,
                                "depth": n.depth,
                                "body": n.body,
                            })
                        }).collect::<Vec<_>>(),
                        "total_chars": payload.total_text_len(),
                        "token_estimate": payload.token_estimate(),
                        "node_count": payload.ranked.len(),
                    });
                    println!("{}", serde_json::to_string(&json_result)?);
                }
                OutputFormat::Text => {
                    println!("Index loaded: {} nodes, {} edges", index.len(), index.edge_count());
                    println!("Dispatch: {}", config.dispatch);
                    println!("Recall: {} nodes, {} chars", payload.ranked_len(), payload.total_text_len());

                    // Use configured dispatch
                    let dispatch_impl = make_dispatch(&config);
                    let answer = dispatch_impl.answer(&payload, &query);
                    println!("\n--- Answer ---\n{}\n", answer);

                    // Write-back
                    let wb = WriteBack::new(root);
                    let path = wb.write_exchange(&query, &answer, &payload.referenced_paths())?;
                    println!("Write-back: {}", path.display());
                }
            }
        }
        Commands::Status { root } => {
            let config = ScoutConfig::new(root.clone());
            let crawler = Crawler::new(config.clone());

            match crawler.load_cache() {
                Ok(index) => {
                    println!("Index (cached): {} nodes, {} edges", index.len(), index.edge_count());
                    println!("Cache location: {}", config.cache_path().display());
                    println!("Dispatch: {}", config.dispatch);
                }
                Err(_) => {
                    println!("No cached index found. Run `scout init --root {}` to build one.", root.display());
                    println!("Dispatch: {}", config.dispatch);
                }
            }
        }
        Commands::Ingest { file, root } => {
            let content = fs::read_to_string(&file)
                .map_err(|e| anyhow::anyhow!("Failed to read {}: {}", file.display(), e))?;

            let path = scout_core::ingest::ingest_file(&content, &root)
                .map_err(|e| anyhow::anyhow!("Ingest failed: {}", e))?;

            println!("Ingested: {}", path.display());
        }
        Commands::Watch { root } => {
            let config = ScoutConfig::new(root.clone());
            let crawler = Crawler::new(config.clone());

            println!("Loading or building index for {}...", root.display());
            let index = crawler.load_or_build()?;
            println!("Index loaded: {} nodes, {} edges", index.len(), index.edge_count());

            let mut watch_loop = WatchLoop::new(index, config);
            let mut handle = watch_loop.start()?;

            println!("Press Ctrl+C to stop watching and save cache...");

            // ctrlc::set_handler blocks until SIGINT, then calls our closure
            let signal = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let signal_clone = signal.clone();
            let thread = std::thread::spawn(move || {
                ctrlc::set_handler(move || {
                    println!("\nStopping watch loop...");
                    signal_clone.store(true, std::sync::atomic::Ordering::SeqCst);
                })
                .expect("failed to set Ctrl+C handler");
            });

            // Wait for Ctrl+C signal to be set
            while !signal.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }

            thread.join().ok();
            let index = handle.stop();
            println!("Final index: {} nodes, {} edges", index.len(), index.edge_count());
        }
        Commands::Writeback { query, answer, root } => {
            let wb = WriteBack::new(root);
            let path = wb.write_exchange(&query, &answer, &[])?;
            println!("Writeback: {}", path.display());
        }
        Commands::Hook { root, budget } => {
            // Read Qwen Code hook input JSON from stdin
            let mut hook_input = String::new();
            std::io::stdin().read_to_string(&mut hook_input)?;

            // Extract prompt text from the hook input JSON
            let prompt: String = serde_json::from_str::<serde_json::Value>(&hook_input)
                .ok()
                .and_then(|v| v.get("prompt").and_then(|p| p.as_str()).map(|s| s.to_string()))
                .unwrap_or_default();

            // Build the hook response — empty context if no prompt
            if prompt.trim().is_empty() {
                let response = serde_json::json!({
                    "decision": "allow",
                    "hookSpecificOutput": {
                        "hookEventName": "UserPromptSubmit",
                        "additionalContext": ""
                    }
                });
                println!("{}", serde_json::to_string(&response)?);
                return Ok(());
            }

            // Run recall
            let config = ScoutConfig::new(root.clone()).with_budget(budget);
            let crawler = Crawler::new(config.clone());
            let index = match crawler.load_or_build() {
                Ok(idx) => idx,
                Err(e) => {
                    // Index failed — return empty context silently
                    let response = serde_json::json!({
                        "decision": "allow",
                        "hookSpecificOutput": {
                            "hookEventName": "UserPromptSubmit",
                            "additionalContext": ""
                        }
                    });
                    eprintln!("scout hook: index error: {e}");
                    println!("{}", serde_json::to_string(&response)?);
                    return Ok(());
                }
            };

            let pipeline = Pipeline::new(config);
            let payload = match pipeline.run(&index, &prompt) {
                Ok(p) => p,
                Err(e) => {
                    let response = serde_json::json!({
                        "decision": "allow",
                        "hookSpecificOutput": {
                            "hookEventName": "UserPromptSubmit",
                            "additionalContext": ""
                        }
                    });
                    eprintln!("scout hook: recall error: {e}");
                    println!("{}", serde_json::to_string(&response)?);
                    return Ok(());
                }
            };

            // Build the context text from recall results
            let context_text = if payload.ranked.is_empty() {
                String::new()
            } else {
                let mut out = String::new();
                out.push_str("--- SCOUT RECALL ---\n");
                out.push_str(&format!(
                    "(recall: {} nodes, {} chars)\n\n",
                    payload.ranked.len(),
                    payload.total_text_len()
                ));
                for node in &payload.ranked {
                    out.push_str(&format!(
                        "## {} (score: {:.2}, depth: {})\nSource: {}\n\n{}\n---\n",
                        node.title, node.score, node.depth, node.path.display(), node.body
                    ));
                }
                out.push_str("--- END RECALL ---\n");
                out
            };

            // Emit Qwen Code hook response JSON
            let response = serde_json::json!({
                "decision": "allow",
                "hookSpecificOutput": {
                    "hookEventName": "UserPromptSubmit",
                    "additionalContext": context_text
                }
            });
            println!("{}", serde_json::to_string(&response)?);
        }
    }

    Ok(())
}
