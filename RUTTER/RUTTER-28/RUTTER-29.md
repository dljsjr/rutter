---
title: "Read an explicit list of session files, with SQL on standard input"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T20:58:51.817Z
updated_at: 2026-11-11T21:59:38.784Z
---

# Read an explicit list of session files, with SQL on standard input

Specification: .sandpiper/docs/sprints/sprint-04.md. First, alone. Own src/scope.rs (SessionFile, discover), src/duckdb.rs, src/extract.rs, the text_blocks call in src/search.rs, src/lib.rs, tests/scope.rs, tests/duckdb.rs, tests/extract.rs. Move session-file discovery into scope::discover, make extract::text_blocks take the file list, take block session ids from SessionFile, and send SQL to duckdb on stdin. Product behavior stays the same. No dependency changes.

---

# Activity Log

## 2026-11-11T20:58:52.226Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T21:01:59.094Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T21:59:38.785Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
