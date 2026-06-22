---
name: spec-driven-implementation
description: Decompose architecture specs and milestones into Goals/Issues, then implement from spec-only without relying on prior code.
source: auto-skill
extracted_at: '2026-06-20T17:07:24.164Z'
---

# Spec-Driven Implementation Workflow

Use this workflow when building a project from architecture specs and milestone definitions, where the implementation must be coded **from specs only** — not extracted or refactored from existing codebases.

## When to use

- The user has architecture + milestone specs but no implementation code
- Prior art exists on the user's machine but should NOT be used as source material
- The spec describes desired behavior and constraints, not implementation details
- You need to decompose high-level specs into atomic, implementable tasks

## Procedure

### Step 1: Read all specs

Read the architecture document, project roadmap, and all milestone files. Understand:
- The laws/non-negotiable constraints
- Component boundaries and data flow
- Milestone ordering and dependencies
- Success criteria for each milestone

### Step 2: Generate Goals per Milestone

For each Milestone, create Goal files under `specs/Milestones/<Milestone>/Goals/`:

```markdown
---
title: G<N>-<Name>
type: "[[Goal]]"
status: open
milestone: "[[<Milestone>]]"
created: YYYY-MM-DD
---
# G<N>: <Descriptive name>

<One paragraph describing the deliverable.>

## Deliverables

- Bullet list of concrete outputs

## Acceptance Criteria

- [ ] Observable, testable checkbox 1
- [ ] Observable, testable checkbox 2
```

**Rules:**
- Each Goal is a cohesive deliverable (not a single file or function)
- Frontmatter uses wikilink format for type/milestone
- Acceptance criteria must be observable and testable (checkboxes)

### Step 3: Generate Issues per Goal

For each Goal, create Issue files under `specs/Milestones/<Milestone>/Issues/`:

```markdown
---
title: I<N>.<M>-<Name>
type: "[[Issue]]"
status: open
goal: "[[<Goal>]]"
created: YYYY-MM-DD
---
# I<N>.<M>: <Descriptive name>

<One paragraph describing the atomic task.>

## Acceptance Criteria

- [ ] Observable, testable checkbox 1
- [ ] Observable, testable checkbox 2
```

**Rules:**
- Each Issue is a single file or small cohesive unit of work
- Issues should be implementable in one session
- Numbering: `I<goal-number>.<issue-within-goal>-<Name>`

### Step 4: Implement in order

Work through Issues sequentially:
1. Read the Issue's acceptance criteria
2. Implement the code that satisfies them
3. Run tests or manual verification
4. Only mark the Issue done when acceptance criteria actually pass

### Step 5: Update spec status

After completing a Goal or Milestone, update the status fields in the spec files from `open` to `done`.

## Key principles

- **Spec is the contract**: The spec describes behavior, not implementation. You design the implementation to satisfy the spec.
- **No prior code**: Even if the user has working code elsewhere, build fresh from the spec. The spec is the sole source of truth.
- **Acceptance criteria are gates**: An Issue is not done until its checkboxes pass. Do not skip or defer them.
- **Goals compose into Milestones**: Complete all Goals under a Milestone to satisfy the Milestone's success criteria.

## Anti-patterns to avoid

- Do not copy code from the user's existing projects — the spec must be the only source
- Do not generate Goals without acceptance criteria — they must be testable
- Do not implement out of order — Milestones must be completed sequentially
- Do not merge multiple Issues into one — keep them atomic for traceability
