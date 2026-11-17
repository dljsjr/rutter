---
title: "Parse --since and --until into UTC bounds and filter extracted entries by time"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T20:58:51.963Z
updated_at: 2026-11-11T21:59:38.888Z
---

# Parse --since and --until into UTC bounds and filter extracted entries by time

Specification: .sandpiper/docs/sprints/sprint-04.md. After RUTTER-29, parallel with RUTTER-30. Own src/time.rs, src/extract.rs, the text_blocks call in src/search.rs, src/lib.rs, Cargo.toml, Cargo.lock, tests/time.rs, tests/extract.rs only. Add jiff 0.2. Bounds are UTC text with millisecond precision and are compared with entry timestamps as text in SQL.

---

# Activity Log

## 2026-11-11T21:01:59.281Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T21:11:16.918Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T21:59:38.888Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
