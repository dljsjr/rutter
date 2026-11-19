---
title: "Fix normalization order, snippet matching, Claude Code title and UTF-8 reading"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-13T18:59:35.095Z
updated_at: 2026-11-19T03:14:42.251Z
---

# Fix normalization order, snippet matching, Claude Code title and UTF-8 reading

Review addition (RUTTER-66 F5, F8, F9, F10). NFKC before lowercase; snippet uses the same normalization; Claude Code name is the last title; Claude Code tables tolerate invalid UTF-8. After RUTTER-67, parallel with RUTTER-68. Spec: .sandpiper/docs/sprints/sprint-09.md#review-addition.

---

# Activity Log

## 2026-11-13T19:18:42.204Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-13T19:33:56.994Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-19T03:14:42.251Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
