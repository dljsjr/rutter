---
title: "Sprint 19: Codex sessions and script tool calls"
status: COMPLETE
resolution: DONE
kind: TASK
priority: HIGH
assignee: AGENT
reporter: USER
created_at: 2026-12-03T00:44:33.456Z
updated_at: 2026-12-04T17:12:57.463Z
---

# Sprint 19: Codex sessions and script tool calls

Sprint document: .sandpiper/docs/sprints/sprint-19.md. --harness codex reads Codex CLI sessions with every command: the Codex home store (sessions/ date folders, archived_sessions/, .jsonl.zst), projects from the first-line working directory, sub-agents as nested sessions, CODEX_THREAD_ID as the active session, both file dialects, tool outcomes, task_complete errors and compaction marks. Script tool calls (pi codemode, Codex exec) get one rule: a failed inner call marks the result and adds its failure text. Changes search-design decisions 20/41, 29, 33 and 39.

---

# Activity Log

## 2026-12-03T15:21:42.900Z

- **title**: Sprint 19: Codex sessions → Sprint 19: Codex sessions and script tool calls
- **description**: updated

## 2026-12-03T15:37:45.187Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-12-04T17:12:57.323Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-12-04T17:12:57.463Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
