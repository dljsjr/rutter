---
title: "Render ranked hits with snippets and a summary line"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-10T23:24:52.823Z
updated_at: 2026-11-11T15:33:28.463Z
depends_on:
  - RUTTER-6
---

# Render ranked hits with snippets and a summary line

Specification: `.sandpiper/docs/sprints/sprint-01.md`, sections Output and Design.

## Work

- `src/output.rs`: `snippet`, `render` and `Hit`.

Own only this file and its tests.

## Acceptance

- Tests cover: whitespace runs become one space; the 160-character limit; the 60-character lead before the first occurrence; the leading and trailing ellipsis rules; case-insensitive occurrence; no occurrence in the original text; text with multi-byte characters is never split; the exact two-line hit format; each of the four summary lines.
- The three checks pass.

---

# Activity Log

## 2026-11-10T23:40:36.380Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T00:00:00.803Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T15:33:28.464Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
