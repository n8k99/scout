#!/usr/bin/env bash
# scout-pre-submit.sh — Prompt-submit hook for ambient recall.
#
# Usage:
#   echo "my query" | ./hooks/scout-pre-submit.sh --root ~/notes
#   ./hooks/scout-pre-submit.sh --root ~/notes "my query"
#
# Outputs a delimited recall context block to stdout.
# Prepends this block to the outgoing prompt in your CLI harness or editor.

set -euo pipefail

SCOUT_BIN="${SCOUT_BIN:-scout}"
ROOT=""
BUDGET="${SCOUT_BUDGET:-4000}"
QUERY=""

# Parse arguments
while [[ $# -gt 0 ]]; do
    case "$1" in
        --root)
            ROOT="$2"
            shift 2
            ;;
        --budget)
            BUDGET="$2"
            shift 2
            ;;
        *)
            if [[ -z "$QUERY" ]]; then
                QUERY="$1"
            fi
            shift
            ;;
    esac
done

# Read query from stdin if not provided as argument
if [[ -z "$QUERY" ]]; then
    QUERY="$(cat)"
fi

if [[ -z "$ROOT" ]]; then
    echo "--- SCOUT RECALL ---"
    echo "Error: --root is required. Usage: $0 --root <path> [query]"
    echo "--- END RECALL ---"
    exit 0
fi

if [[ -z "$QUERY" ]]; then
    echo "--- SCOUT RECALL ---"
    echo "(empty query — no recall)"
    echo "--- END RECALL ---"
    exit 0
fi

# Run scout recall
RECALL_OUTPUT=$("${SCOUT_BIN}" recall "$QUERY" --root "$ROOT" --budget "$BUDGET" 2>&1) || true

# Extract the context block
echo "--- SCOUT RECALL ---"
echo "${RECALL_OUTPUT}" | sed -n '/^Recall:/,/--- Answer ---/p' | head -n -1
echo ""
echo "(Answer follows from the reasoning service)"
echo "--- END RECALL ---"
