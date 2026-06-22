# Dispatch Layer

The Dispatch Layer is the single point where local memory meets remote reasoning.

Implementations:
- **Local Dispatch** — offline stub, no network (M01)
- **Qwen Dispatch** — calls Qwen Cloud via the reasoning service (M03)

The dispatch is configurable and pluggable. It receives a payload from the
[[Recall Pipeline]] and returns a completion. See [[Architecture]] for the
overall data flow.
