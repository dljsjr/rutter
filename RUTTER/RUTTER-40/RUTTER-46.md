---
title: "Default the harness to the caller and leave out the copy of the active Pi session"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-12T19:28:35.050Z
updated_at: 2026-11-12T19:43:46.114Z
---

# Default the harness to the caller and leave out the copy of the active Pi session

Specification: .sandpiper/docs/sprints/sprint-06.md, section Caller addition. Approved by Doug on 2026-11-12. Without --harness, take the harness from AI_AGENT. Under claude-code, the active sessions also include the Claude Code session ids that a private provider extension records in the pi session named by SANDPIPER_SESSION_FILE. The Scope line names the harness. One implementer.

---

# Activity Log

## 2026-11-12T19:28:35.144Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T19:40:18.462Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T19:43:46.115Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
