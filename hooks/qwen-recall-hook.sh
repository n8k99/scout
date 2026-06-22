#!/usr/bin/env bash
# qwen-recall-hook.sh — UserPromptSubmit hook for Qwen Code.
#
# Qwen Code calls this on every prompt submission.
# Input: JSON via stdin from Qwen Code's hook system.
# Output: JSON to stdout with { "decision": "allow", "hookSpecificOutput": { "additionalContext": "..." } }
#
# Scout recall fires against the configured corpus root (default: ~),
# making the wikilink graph walk the primary memory mechanism.
# No external dependencies — the scout binary handles the full protocol.

set -euo pipefail

# Scout binary location — prefer release build
SCOUT_BIN="${SCOUT_BIN:-/home/n8k99/Development/scout/target/release/scout}"

# Corpus root for ambient recall. Default: ~ (entire laptop).
# Override with SCOUT_ROOT env var.
SCOUT_ROOT="${SCOUT_ROOT:-$HOME}"

# Token budget for recall assembly.
SCOUT_BUDGET="${SCOUT_BUDGET:-4000}"

# Stdin from Qwen Code contains the hook input JSON.
# exec replaces this shell with scout, preserving stdin/stdout flow.
exec "$SCOUT_BIN" hook --root "$SCOUT_ROOT" --budget "$SCOUT_BUDGET"
