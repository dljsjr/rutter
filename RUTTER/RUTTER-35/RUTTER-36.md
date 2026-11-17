---
title: "Add the sessions command line and share the scope options"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-11T22:12:25.543Z
updated_at: 2026-11-11T23:14:48.708Z
---

# Add the sessions command line and share the scope options

Specification: .sandpiper/docs/sprints/sprint-05.md. First, alone. Own src/cli.rs, src/main.rs, src/output.rs (selection_scope_line), its call in src/search.rs, src/lib.rs, src/summary.rs (SessionSummary type only), empty src/sessions_output.rs and src/sessions.rs, tests/cli.rs, tests/output.rs. Move the five scope options into cli::ScopeArgs with flatten, make one main.rs function from ScopeArgs to Scope and TimeRange, add Command::Sessions with a not-implemented error. search behavior stays the same.

---

# Activity Log

## 2026-11-11T22:12:26.129Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-11T22:20:20.577Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T23:14:48.709Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
