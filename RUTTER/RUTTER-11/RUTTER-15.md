---
title: "Wire the counts into search and test the slice end to end"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-11T16:00:29.140Z
updated_at: 2026-11-11T16:39:26.176Z
depends_on:
  - RUTTER-13
  - RUTTER-14
---

# Wire the counts into search and test the slice end to end

Specification: `.sandpiper/docs/sprints/sprint-02.md`, all of Behaviour.

## Work

- `search` splits the extracted blocks by kind, ranks the searched blocks and counts matches in every other conversation kind.
- End-to-end tests of every rule in Behaviour, against the fixtures.

## Acceptance

- End-to-end tests cover each new kind, `all`, `--exclude`, the statistics over searched blocks only, and the not-searched line in each of its forms.
- The checks pass.

---

# Activity Log

## 2026-11-11T16:15:53.703Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T16:28:31.580Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T16:39:26.177Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
