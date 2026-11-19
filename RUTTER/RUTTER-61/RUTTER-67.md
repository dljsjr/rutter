---
title: "Identify the active session by file, read PI_ variables, and harden listing"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-13T18:59:34.989Z
updated_at: 2026-11-19T03:14:42.159Z
---

# Identify the active session by file, read PI_ variables, and harden listing

Review addition (RUTTER-66 F1, F6, F7, F12, F13). Active caller by canonical PI_SESSION_FILE; a nested caller leaves out itself and its parent's top-level session, siblings stay. PI_SESSION_ID/PI_SESSION_FILE replace the SANDPIPER_ variables. Lazy nested walk; vanished files skipped; one-line read errors. Broken pipe exits 0. --project expands ~. Lenient reading of the session file. First, alone. Spec: .sandpiper/docs/sprints/sprint-09.md#review-addition.

---

# Activity Log

## 2026-11-13T18:59:35.157Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-13T19:18:42.108Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-19T03:14:42.159Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
