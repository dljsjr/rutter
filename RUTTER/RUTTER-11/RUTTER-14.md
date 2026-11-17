---
title: "Count matches in unsearched kinds and render the not-searched line"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-11T16:00:29.093Z
updated_at: 2026-11-11T16:39:26.133Z
depends_on:
  - RUTTER-12
---

# Count matches in unsearched kinds and render the not-searched line

Specification: `.sandpiper/docs/sprints/sprint-02.md`, sections Matching, ranking and counting, Output and Design.

## Work

- `rank::count_matches`.
- `output::render` takes the unsearched kinds with their counts and prints the line. The call in `search` passes an empty list until RUTTER-15.

## Acceptance

- Tests cover `count_matches` and the exact text of the line, including its absence.
- The checks pass.

---

# Activity Log

## 2026-11-11T16:08:19.444Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T16:15:53.361Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T16:39:26.134Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
