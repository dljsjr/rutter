---
title: "Normalise text, match every term and rank with BM25"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-10T23:24:52.754Z
updated_at: 2026-11-11T15:33:28.418Z
depends_on:
  - RUTTER-6
---

# Normalise text, match every term and rank with BM25

Specification: `.sandpiper/docs/sprints/sprint-01.md`, sections Matching and ranking and Design.

## Work

- `src/normalize.rs`: `normalize` and `normalize_all`.
- `src/rank.rs`: `terms`, `rank` and `Match`.

Own only these two files and their tests.

## Acceptance

- Tests cover: lowercase of ASCII and non-ASCII text; NFKC folding of full-width and compatibility characters; `normalize_all` equals `normalize` on each input; term splitting and removal of repeats; a keyword with no terms gives no terms; a block must hold every term; substring matches inside longer words; `tf` counts non-overlapping occurrences; scores equal hand-computed BM25 values; no blocks and no matches both give an empty result.
- The three checks pass.

---

# Activity Log

## 2026-11-10T23:40:36.318Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T00:00:00.754Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T15:33:28.419Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
