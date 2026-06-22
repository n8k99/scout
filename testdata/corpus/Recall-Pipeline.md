# Recall Pipeline

The Recall Pipeline walks the wikilink graph to find relevant context for a query.

Stages:
1. **Parser** — extract seed terms from the query
2. **Walker** — BFS/DFS from seeds through forward and backward edges
3. **Cascade** — tier scoring with decay per hop
4. **Ranker** — enforce token budget
5. **Assembler** — build the payload for reasoning

The pipeline is part of the [[Memory Engine]]. It uses the [[Crawler]]'s index
as its graph source.

```
This [[FakeLink]] inside a code block should NOT be extracted.
```
