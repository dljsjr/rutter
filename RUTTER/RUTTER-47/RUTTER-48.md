---
title: "Add the --format option, the TOON and JSON renderer, and show documents"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-12T20:26:35.736Z
updated_at: 2026-11-12T21:48:10.546Z
---

# Add the --format option, the TOON and JSON renderer, and show documents

Specification: .sandpiper/docs/sprints/sprint-07.md. First, alone. Own Cargo.toml and Cargo.lock (add toon-format 0.7.0 with default-features = false), src/format.rs (new: Format, render), src/lib.rs, src/cli.rs (global --format), src/main.rs, src/block.rs and src/harness.rs (Serialize through Display), src/output.rs (ScopeLine Serialize, selection_scope), src/context.rs (derive Serialize), src/show.rs, the format parameter and temporary not-implemented error in src/search.rs and src/sessions.rs, tests/format.rs, tests/cli.rs, tests/show.rs, tests/output.rs, and the library call plus temporary test in tests/search.rs and tests/sessions.rs. show prints its document; text output unchanged.

---

# Activity Log

## 2026-11-12T20:34:05.604Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T20:44:59.813Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T21:48:10.547Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
