---
title: "Drop vanished files and non-session files from queries"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-13T18:59:35.046Z
updated_at: 2026-11-19T03:14:42.203Z
---

# Drop vanished files and non-session files from queries

Review addition (RUTTER-66 F2, F4). Retry without files DuckDB cannot open because they vanished, at most three times; sessions lists only files with a session row. After RUTTER-67, parallel with RUTTER-69. Spec: .sandpiper/docs/sprints/sprint-09.md#review-addition.

---

# Activity Log

## 2026-11-13T19:18:42.155Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-13T19:39:27.438Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-19T03:14:42.203Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
