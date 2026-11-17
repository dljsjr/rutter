---
title: "Wire show --around and verify the full CLI"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T17:10:23.210Z
updated_at: 2026-11-11T19:47:26.553Z
---

# Wire show --around and verify the full CLI

Specification: .sandpiper/docs/sprints/sprint-03.md. Last, after retrieval and rendering integration. Own src/show.rs, final src/main.rs dispatch, src/lib.rs, tests/show.rs, and only the temporary show_reports_not_implemented_without_search_output test in tests/cli.rs. Replace that stub assertion as real wiring replaces the deliberate error. Add end-to-end tests for defaults, bounded windows, search-to-show, metadata, forks, errors and source immutability. Preserve search. Strict TDD and all checks before commits.

---

# Activity Log

## 2026-11-11T17:16:21.774Z

- **description**: added (1 line)

## 2026-11-11T17:30:39.981Z

- **description**: updated

## 2026-11-11T17:47:51.041Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T17:56:47.673Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T19:47:26.554Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
