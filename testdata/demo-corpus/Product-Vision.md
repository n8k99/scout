---
title: Atlas Product Vision
---

# Atlas Product Vision

Atlas is a knowledge management platform for small teams. We believe that the best
memory system is one that works with how people already think — using notes, links,
and conversations.

Our [[Architecture]] is local-first. The [[Memory Engine]] ensures no data ever
leaves the user's machine unless they explicitly choose to send a query to the
[[Dispatch Layer]] for reasoning.

Key differentiator: we use graph-walk retrieval, not vector embeddings. See
[[Why No Vectors]] for the technical argument.
