---
title: M06-Harness-Plugin
type: "[[Milestone]]"
icon: 🔌
Lifestage: "🌱 Seed"
status: open
assigned: "Qwen"
project: "[[Scout]]"
parent_project: "[[Scout]]"
domain: "[[The Commons]]"
owner: "[[Nathan]]"
description: "Expose Scout recall as both a library crate and a CLI hook protocol so any CLI agent harness (Qwen, Claude, custom) can plug into ambient recall."
priority: high
repository: "https://github.com/n8k99/scout"
created: 2026-06-22
tags: [harness, plugin, library, cli, integration]
---
# 🔌M06-Harness-Plugin

## Objective

Make Scout pluggable into any CLI agent harness. A harness should be able to
integrate ambient recall with two lines of code (library) or a shell hook
(JSON CLI protocol). The same underlying engine powers both paths.

## Success Criteria

- [ ] `scout-harness` crate published in workspace — exposes `RecallHandle` with
      `new(root)`, `recall(query) -> RecallResult`, and `writeback(query, answer)`
- [ ] `scout recall` gains `--format json` flag — outputs machine-parseable ranked
      slice with node paths, scores, titles, and body text
- [ ] `scout writeback` CLI subcommand — persists a query+answer exchange as a
      dated, wikilinked markdown record in the memory root
- [ ] Existing `scout recall` human-readable output unchanged (backward compatible)
- [ ] Library crate has zero new heavy dependencies beyond what scout-core already uses
- [ ] Integration test: library path produces identical output to CLI JSON path
- [ ] README documents both integration patterns (library + CLI hook)

## Context

**Project:** [[Scout]]
**Domain:** [[The Commons]]
**Assigned:** Qwen

Scout's engine (scout-core) already has all the pieces: Pipeline, Payload,
WriteBack, Crawler. What's missing is a clean, harness-facing API surface that
doesn't require knowing Scout's internal module structure. The library crate
wraps the engine into a single-handle API; the CLI JSON mode lets non-Rust
harnesses (Python, shell, Node) participate via subprocess.

## Expected Goals

- G01: scout-harness library crate — single-handle API for Rust consumers
- G02: CLI hook protocol — JSON output + writeback subcommand
- G03: Integration tests + documentation

## Notes

This is purely software — no human-side tasks. M05 (human tasks: deploy, video,
submit) remains separate. The harness plugin makes Scout portable beyond the
Qwen Code harness it was originally designed for.
