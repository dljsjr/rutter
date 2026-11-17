---
title: "Print the session listing as TOON and JSON documents"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-12T20:26:35.832Z
updated_at: 2026-11-12T21:48:10.763Z
---

# Print the session listing as TOON and JSON documents

Specification: .sandpiper/docs/sprints/sprint-07.md. After RUTTER-48, in parallel with RUTTER-49. Own src/sessions.rs and tests/sessions.rs. Private report type deriving Serialize: sessions rows (session_id, last_activity, last_entry_id, started, cwd, name, user_messages, assistant_messages, first_user_snippet), total, scope. Text comes from the same value through sessions_output::render and output::scope_line, unchanged. Remove the temporary not-implemented error and its test.

---

# Activity Log

## 2026-11-12T20:44:59.912Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T20:57:50.044Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T21:48:10.765Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
