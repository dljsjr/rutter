---
title: "Move Pi behind the three tables"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-12T17:37:45.974Z
updated_at: 2026-11-12T19:43:45.896Z
---

# Move Pi behind the three tables

Specification: .sandpiper/docs/sprints/sprint-06.md. After RUTTER-41, parallel with RUTTER-43. Own src/harness/pi.rs, src/extract.rs, src/session.rs, src/summary.rs, their calls in src/search.rs and src/sessions.rs, tests/extract.rs, tests/session.rs, tests/summary.rs. Refactor: one query each over entries, blocks and sessions; no file-format column outside src/harness/. Existing tests stay green; the two changed rules get failing tests first.

---

# Activity Log

## 2026-11-12T17:48:32.053Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T17:55:53.880Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T19:43:45.898Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
