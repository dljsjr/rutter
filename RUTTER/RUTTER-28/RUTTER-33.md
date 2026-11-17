---
title: "Search and show a session directory with --session-dir"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-11T21:43:53.239Z
updated_at: 2026-11-11T21:59:39.011Z
---

# Search and show a session directory with --session-dir

Specification: .sandpiper/docs/sprints/sprint-04.md, section Session directory addition. Requested by Doug during the sprint 4 test drive: some setups keep session files directly in one directory (Pi's --session-dir layout), which --dir cannot read. Add the global --session-dir option for search and show, scope::Source and a shared file listing, and remove the directory walk from session.rs. One implementer.

---

# Activity Log

## 2026-11-11T21:43:53.336Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T21:48:42.538Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T21:59:39.012Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
