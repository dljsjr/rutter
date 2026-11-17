---
title: "Select session files by project, session and active session; render the Scope line"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T20:58:51.892Z
updated_at: 2026-11-11T21:59:38.838Z
---

# Select session files by project, session and active session; render the Scope line

Specification: .sandpiper/docs/sprints/sprint-04.md. After RUTTER-29, parallel with RUTTER-31. Own src/scope.rs (Project, Target, Scope, Selection, select), src/output.rs (ScopeLine, scope_line), tests/scope.rs, tests/output.rs only. No file-system access in Project::resolve. render stays unchanged. No dependency changes.

---

# Activity Log

## 2026-11-11T21:01:59.187Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T21:11:16.862Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T21:59:38.839Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
