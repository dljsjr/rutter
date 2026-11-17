---
title: "Add the six kinds and the include and exclude options"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-11T16:00:29.003Z
updated_at: 2026-11-11T16:39:26.048Z
---

# Add the six kinds and the include and exclude options

Specification: `.sandpiper/docs/sprints/sprint-02.md`, sections Command line, Output (summary line) and Design.

## Work

- `Kind` with six variants, the kind names, `Kind::ALL`.
- `--include` and `--exclude`, and `searched_kinds` with the selection rules.
- `search` takes the searched kinds and searches only blocks of those kinds. Extraction still returns only `user` and `assistant` blocks.
- The summary line names the searched kinds.

## Acceptance

- Tests cover every selection rule, each usage error, and searches that include only `user`, only `assistant`, and a kind that has no blocks yet.
- The checks pass.

---

# Activity Log

## 2026-11-11T16:00:29.239Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T16:08:19.185Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T16:39:26.049Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
