---
title: "Print search results as TOON and JSON documents"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-12T20:26:35.785Z
updated_at: 2026-11-12T21:48:10.645Z
---

# Print search results as TOON and JSON documents

Specification: .sandpiper/docs/sprints/sprint-07.md. After RUTTER-48, in parallel with RUTTER-50. Own src/search.rs and tests/search.rs. Private report type deriving Serialize: hits (session_id, entry_id, timestamp, kind, score as the two-decimal text value, snippet), total, searched, not_searched (kind, count), scope. Text comes from the same value through output::render and output::scope_line, unchanged. Remove the temporary not-implemented error and its test.

---

# Activity Log

## 2026-11-12T20:44:59.859Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T21:03:06.051Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T21:48:10.646Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
