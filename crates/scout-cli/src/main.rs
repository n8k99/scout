use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use scout_core::{ScoutConfig, DispatchType, crawl::Crawler, recall::Pipeline, persist::WriteBack, dispatch::{LocalDispatch, QwenDispatch, Dispatch}, watch::WatchLoop};
use std::path::PathBuf;
use std::fs;

#[derive(Clone, ValueEnum)]
enum DispatchArg {
    Local,
    Qwen,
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
        Commands::Recall { query, root, budget, dispatch, service_url } => {
            let config = make_config(root.clone(), budget, &dispatch, &service_url);
            let crawler = Crawler::new(config.clone());
            let index = crawler.load_or_build()?;
            println!("Index loaded: {} nodes, {} edges", index.len(), index.edge_count());
            println!("Dispatch: {}", config.dispatch);

            let pipeline = Pipeline::new(config.clone());
            let payload = pipeline.run(&index, &query)?;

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
    }

    Ok(())
}
