---
title: "Extract all six conversation kinds in one scan and extend the fixtures"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-11T16:00:29.045Z
updated_at: 2026-11-11T16:39:26.092Z
depends_on:
  - RUTTER-12
---

# Extract all six conversation kinds in one scan and extend the fixtures

Specification: `.sandpiper/docs/sprints/sprint-02.md`, sections Text blocks, Design and Fixtures.

## Work

- `text_blocks` returns the blocks of all six kinds from one `read_json` over the files, without copying image data or thinking signatures.
- The fixture additions and `fixtures/README.md`.

## Acceptance

- Tests pin the exact blocks of every kind against the fixture table, and each rule in Text blocks.
- The sprint 1 end-to-end tests pass unchanged.
- The checks pass.

---

# Activity Log

## 2026-11-11T16:08:19.324Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T16:15:53.232Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T16:39:26.092Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
