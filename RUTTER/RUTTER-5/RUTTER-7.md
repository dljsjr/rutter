---
title: "Run SQL through the duckdb command and extract user and assistant text blocks"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-10T23:24:52.693Z
updated_at: 2026-11-11T15:33:28.374Z
depends_on:
  - RUTTER-6
---

# Run SQL through the duckdb command and extract user and assistant text blocks

Specification: `.sandpiper/docs/sprints/sprint-01.md`, sections Files, Text blocks, Errors and Design.

## Work

- `src/duckdb.rs`: `query`, which runs the `duckdb` command and returns typed rows.
- `src/extract.rs`: `text_blocks`, which returns every user and assistant text block under a session root.

Own only these two files and their tests.

## Acceptance

- Tests against `fixtures/sessions/` cover: list-form and string-form content; several text blocks in one entry; no block from any kind that is not searched; no block from either sub-agent layout; the cut-off line is skipped; empty text is dropped; the session id rule; a session root with no session files is an error that names the directory.
- Tests cover a missing `duckdb` command and a failing SQL statement.
- A session root whose path holds a single quote or a space works.
- The three checks pass.

---

# Activity Log

## 2026-11-10T23:40:36.263Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T00:00:00.710Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T15:33:28.374Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
