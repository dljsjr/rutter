---
title: "Sprint 1: keyword search over user and assistant text"
status: COMPLETE
resolution: DONE
kind: TASK
priority: HIGH
assignee: AGENT
reporter: USER
created_at: 2026-11-10T23:24:52.576Z
updated_at: 2026-11-11T15:33:28.557Z
---

# Sprint 1: keyword search over user and assistant text

Deliver the first vertical slice: `rutter search --keyword 'some words'` finds user and assistant text across the real session directory and prints ranked hits.

The specification is `.sandpiper/docs/sprints/sprint-01.md`. The subtasks follow its Tasks table.

## Acceptance

- The checks in the sprint document pass.
- End-to-end tests cover every rule in its Behaviour section.
- A search of the real session directory finishes in under 2 seconds.
- The user has test-driven the slice with the commands in its Test drive section.

---

# Activity Log

## 2026-11-10T23:25:12.536Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T00:06:09.611Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T15:33:28.558Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
