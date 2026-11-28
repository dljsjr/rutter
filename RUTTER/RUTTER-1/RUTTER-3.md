---
title: "Define classifier output JSON schema"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-09T17:48:40.690Z
updated_at: 2026-11-28T20:40:55.821Z
depends_on:
  - RUTTER-2
---

# Define classifier output JSON schema

Define the JSON Schema that every classifier sub-agent output must satisfy.

## Requirements

- Version the schema from day one (`schema_version` field).
- Identify the run (curated or exploratory), the classifier model, and the batch.
- Every judgment is traceable to raw coordinates (source file and entry id or line).
- Capture the classifier's judgment with a short rationale and a confidence.
- Leave room for findings that do not fit any category, and for comments that challenge the PRD.
- Outputs from every batch, classifier, and run must be joinable for comparison.
- Validatable with a standard JSON Schema validator after each batch.

## Schema version 1 (2026-11-09)

- File: `schemas/classification.v1.schema.json`. Validator: `scripts/validate_classification.py SCHEMA BATCH_FILE OUTPUT` (tests: `sh tests/validate_classification_test.sh`).
- Grain: one judgment per batch line, plus rules the classifier proposes and free observations.
- Categories: none. Each judgment carries one retrieval value from 0 to 3 (never worth retrieving; helps a reader make sense of neighbours; worth finding for some questions; exactly what someone recovering context would look for), a confidence, and the classifier's own words for what the entry is (`what`) and why it has that value (`why`). `value_paths` names the fields that hold the value. `partial` marks an entry the classifier could not read whole.
- Coordinates: the line number in the batch file and the entry's own `id`. The validator checks that every line is judged exactly once and that each `id` matches the entry. `manifest.tsv` maps a batch line to its source file and line.
- Rule selectors use `type`, `role`, `custom_type`, `tool_name` and a free-text `condition`, so rules from different classifiers can be grouped.
- The envelope repeats `run`, `batch` and `classifier` from the task brief.
- Pilot: the two outputs that completed (Haiku, Luna) both validated. Validity did not catch templated judgments or judgments made from clipped lines; see RUTTER-4.

## Open questions

- Rules from separate batches arrive independently and will overlap or conflict; reconciliation needs to merge them.
- The exploratory run has no batch files. It needs a per-judgment source file field, which version 1 lacks.

---

# Activity Log

## 2026-11-09T18:08:12.405Z

- **description**: 13 lines → updated (15 lines)

## 2026-11-09T18:18:02.267Z

- **description**: 15 lines → updated (17 lines)

## 2026-11-10T01:26:36.299Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-10T01:58:10.687Z

- **description**: 17 lines → updated (26 lines)

## 2026-11-10T01:58:10.756Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-28T20:40:55.821Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
