---
title: "Carry checked search terms and remove redundant search guards"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T19:02:13.814Z
updated_at: 2026-11-11T19:41:48.831Z
---

# Carry checked search terms and remove redundant search guards

Specification: sprint-03.md Cleanup contract. Own src/rank.rs, src/search.rs, src/cli.rs, src/main.rs, tests/rank.rs, tests/search.rs and tests/cli.rs. Introduce private nonempty rank::Terms via rank::terms returning Result, parse once at CLI boundary, pass checked terms through search/rank/count. Remove redundant empty checks, zero-length scoring fallback, impossible hit-index filtering and excluded-kind fallback. Preserve rankings, matching, counts, CLI errors and valid output. Keep code small; no new dependencies, silent drop paths or defensive replacements. Do not edit output.rs or .sandpiper. Baseline-green refactor; test changed boundary behavior first.

---

# Activity Log

## 2026-11-11T19:03:28.692Z

- **description**: added (1 line)

## 2026-11-11T19:07:57.030Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T19:17:19.748Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T19:41:48.832Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
