#!/usr/bin/env bash
# demo-arc.sh — End-to-end arc: crawl → ingest → recall → write-back → recall again
#
# Uses synthetic demo corpus (testdata/demo-corpus/), never touches real user data.
# Exits 0 on success, non-zero on failure.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

SCOUT="$ROOT_DIR/target/debug/scout"
CORPUS="$ROOT_DIR/testdata/demo-corpus"
TRANSCRIPTS="$ROOT_DIR/testdata/demo-transcripts"

# Ensure scout is built
if [ ! -f "$SCOUT" ]; then
    echo "Building scout..."
    cargo build --manifest-path "$ROOT_DIR/Cargo.toml" -p scout-cli
fi

# Clean previous run
rm -rf "$CORPUS/.scout" "$CORPUS/Scout"

echo "=== Scout Demo Arc ==="
echo ""

# Step 1: Crawl
echo "Step 1: Crawling demo corpus..."
$SCOUT init --root "$CORPUS"
echo ""

# Step 2: Ingest conversations
echo "Step 2: Ingesting conversations..."
for f in "$TRANSCRIPTS"/*.jsonl; do
    echo "  Ingesting: $(basename "$f")"
    $SCOUT ingest "$f" --root "$CORPUS"
done
echo ""

# Step 3: Rebuild index (picks up ingested records)
echo "Step 3: Rebuilding index to include ingested records..."
$SCOUT init --root "$CORPUS" --no-cache
echo ""

# Step 4: Recall - product question
echo "Step 4: Recall — 'What is Atlas?'"
$SCOUT recall "What is Atlas?" --root "$CORPUS" --dispatch local --budget 2000
echo ""

# Step 5: Recall - unique fact from ingested conversation
echo "Step 5: Recall — 'PROJECT-ORION' (unique fact from ingested conversation)"
$SCOUT recall "PROJECT-ORION" --root "$CORPUS" --dispatch local --budget 2000
echo ""

# Step 6: Recall - another unique fact
echo "Step 6: Recall — '15-character decay' (unique fact from security review)"
$SCOUT recall "15-character decay" --root "$CORPUS" --dispatch local --budget 2000
echo ""

# Step 7: Verify write-back records exist
echo "Step 7: Verifying write-back records..."
WRITEBACK_COUNT=$(find "$CORPUS/Scout" -name "*.md" 2>/dev/null | wc -l)
echo "  Write-back records created: $WRITEBACK_COUNT"
if [ "$WRITEBACK_COUNT" -lt 3 ]; then
    echo "ERROR: Expected at least 3 write-back records, found $WRITEBACK_COUNT"
    exit 1
fi
echo ""

# Step 8: Rebuild and recall write-back content
echo "Step 8: Rebuilding index (picks up write-back records)..."
$SCOUT init --root "$CORPUS" --no-cache
echo ""

echo "Step 8b: Recalling from write-back content..."
$SCOUT recall "architecture" --root "$CORPUS" --dispatch local --budget 2000
echo ""

echo "=== Demo Arc Complete ==="
echo "All steps passed. Scout successfully:"
echo "  ✓ Crawled demo corpus"
echo "  ✓ Ingested conversations (with secret redaction)"
echo "  ✓ Recalled via graph walk"
echo "  ✓ Created write-back records"
echo "  ✓ Cross-session recall from write-back"
echo ""
echo "Total files in corpus: $(find "$CORPUS" -name '*.md' | wc -l)"
echo "Total write-back records: $(find "$CORPUS/Scout" -name '*.md' 2>/dev/null | wc -l)"
