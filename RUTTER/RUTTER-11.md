---
title: "Sprint 2: include and exclude over the conversation kinds"
status: COMPLETE
resolution: DONE
kind: TASK
priority: HIGH
assignee: AGENT
reporter: USER
created_at: 2026-11-11T16:00:28.959Z
updated_at: 2026-11-11T16:39:26.223Z
---

# Sprint 2: include and exclude over the conversation kinds

Deliver the second vertical slice: `rutter search` takes `--include` and `--exclude` over the six conversation kinds, and every search ends with a line that counts the matches in the kinds it did not search.

The specification is `.sandpiper/docs/sprints/sprint-02.md`. The subtasks follow its Tasks table.

## Acceptance

- The checks pass.
- End-to-end tests cover every rule in its Behaviour section.
- A default search of the real session directory finishes in under 2 seconds on an otherwise idle machine; time and peak memory are recorded.
- The user has test-driven the slice with the commands in its Test drive section.

---

# Activity Log

## 2026-11-11T16:00:29.191Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T16:28:31.632Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T16:39:26.224Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
