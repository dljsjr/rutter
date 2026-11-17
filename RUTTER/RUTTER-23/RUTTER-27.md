---
title: "Render canonical kinds without sorting them again"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T19:02:13.951Z
updated_at: 2026-11-11T19:41:48.949Z
---

# Render canonical kinds without sorting them again

Specification: sprint-03.md Cleanup contract. Own src/output.rs, tests/output.rs and only missing_timestamps_leave_empty_fields_for_anchor_and_other_entries in tests/show_output.rs. Render searched and not_searched lists in supplied order, because producers already guarantee canonical order. Remove/rewrite the two unordered-input tests to represent reachable canonical inputs. Remove the missing-timestamp-only formatting contract or use normal producer metadata instead; do not modify show_output.rs. Preserve output for supported callers, snippets and all valid formatting. Refactor-stage baseline green before/after; do not manufacture RED. No .sandpiper/dependencies.

---

# Activity Log

## 2026-11-11T19:03:28.784Z

- **description**: added (1 line)

## 2026-11-11T19:07:57.116Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T19:17:19.814Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T19:41:48.951Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
