# M04 Deploy + Prove — Status

## What's built
- **3 crates:** scout-core (engine), scout-cli (CLI), scout-server (reasoning service)
- **52 tests passing**
- **Lazy-body architecture:** index stores metadata only, bodies loaded on recall
- **Parallel recall:** body loading is parallelized via rayon
- **Inverse link map:** O(1) wikilink seed matching
- **Walk cap:** max 500 nodes visited per recall (configurable)
- **Postcard serialization:** smaller/faster than bincode

## Current performance (79,812 files)
- **Crawl:** ~5min (parallel 8KB reads per file, metadata-only index)
- **Recall:** ~20s (cache load + 500-node walk + parallel body reads)
- **Index cache:** 178MB on disk (postcard compressed)

## Remaining optimizations (when you're ready)
1. **Incremental indexing** — only re-index changed files since last crawl
2. **Smarter walk cap** — adaptive based on corpus size
3. **Index cache compression** — lz4/zstd on the bin file
4. **Concurrent body reading** — memory-map or async I/O for body loads

## Human tasks (M05)
- ⚠️ **Restore Alibaba billing/funding — CLAIMED 2026-06-22, UNVERIFIED.** `~/Mail` has no payment/recharge confirmation; latest Alibaba mail is "Free Quota Used Up" (2026-06-20). Verify in Alibaba Console billing before trusting access.
- Provision ECS instance on Alibaba Cloud — *next: spin up box + land one successful Qwen Cloud API call (closes Phase-0 gate)*
- Deploy scout-server with Docker
- Record deployment proof + 3-min demo video
- Submit on Devpost

## Key files
- Engine: `crates/scout-core/src/`
- CLI: `crates/scout-cli/src/main.rs`
- Server: `crates/scout-server/src/main.rs`
- Spec hierarchy: `specs/Milestones/M01-M04/`
- Demo corpus: `testdata/demo-corpus/`
- Demo arc script: `scripts/demo-arc.sh`
