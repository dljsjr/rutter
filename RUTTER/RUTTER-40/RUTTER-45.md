---
title: "Make a Claude Code entry a message, not a line"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-12T18:44:49.630Z
updated_at: 2026-11-12T19:43:46.060Z
---

# Make a Claude Code entry a message, not a line

Specification: .sandpiper/docs/sprints/sprint-06.md, section Message addition. Doug asked on 2026-11-12 for the most deterministic, accurate and simple mapping, after show stopped at false forks from parallel tool calls. Group lines by message.id and tool_use_id, order by file line. Only src/harness/claude_code.rs changes in the product; fixtures README and tests follow. One implementer.

---

# Activity Log

## 2026-11-12T18:44:49.727Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T19:02:59.496Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T19:43:46.061Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
