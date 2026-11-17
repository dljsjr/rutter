---
title: "Require producer metadata at the DuckDB decoding boundary"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T19:02:13.693Z
updated_at: 2026-11-11T19:41:48.725Z
---

# Require producer metadata at the DuckDB decoding boundary

Specification: sprint-03.md Cleanup contract. After RUTTER-24, own src/extract.rs, src/session.rs, tests/extract.rs, tests/session.rs and tests/show.rs. Require ids/timestamps as String at serde decoding boundaries; remove optional empty-value defaults and null-id SQL filter. Update invented fixtures with required metadata, and remove only id-less part of header test. Boundary rejection tests must fail before implementation, not defend impossible downstream states. Real corpus metadata check found no missing fields in 150936 entries. Preserve malformed-line tolerance, all content and real errors. No .sandpiper/dependency edits.

---

# Activity Log

## 2026-11-11T19:03:28.590Z

- **description**: added (1 line)

## 2026-11-11T19:07:56.943Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T19:17:19.685Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T19:41:48.727Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
