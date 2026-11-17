---
title: "Wire rutter search end to end"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-10T23:24:52.899Z
updated_at: 2026-11-11T15:33:28.509Z
depends_on:
  - RUTTER-7
  - RUTTER-8
  - RUTTER-9
---

# Wire rutter search end to end

Specification: `.sandpiper/docs/sprints/sprint-01.md`, all of Behaviour.

## Work

- `src/search.rs`: `search`, which extracts, normalises, ranks, sorts and renders.
- `src/main.rs` and `src/cli.rs`: replace the placeholder with the real search and the error handling.
- End-to-end tests that run the binary against `fixtures/sessions/`.

## Acceptance

- End-to-end tests cover every rule in Behaviour: hits from both kinds and both folders; the ordering and tie rules; `--limit` and the truncated summary line; every marker word of an unsearched kind gives no match; normalisation of keyword and text; exit statuses 0, 1 and 2; each error message.
- The three checks pass.

---

# Activity Log

## 2026-11-11T00:00:00.849Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T00:06:09.566Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T15:33:28.510Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
