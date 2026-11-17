---
title: "Add the Harness type, the --harness option and harness-aware listing"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-12T17:37:45.930Z
updated_at: 2026-11-12T19:43:45.815Z
---

# Add the Harness type, the --harness option and harness-aware listing

Specification: .sandpiper/docs/sprints/sprint-06.md. First, alone. Own src/harness.rs (all five methods), stub src/harness/pi.rs and src/harness/claude_code.rs, src/scope.rs (Location, Source with harness, listing and Project::resolve by harness), src/cli.rs, src/main.rs, src/lib.rs, tests/harness.rs, tests/scope.rs, tests/cli.rs, and the lines elsewhere that the Source change breaks. --harness pi behaves as before; --harness claude-code fails with a temporary not-implemented error.

---

# Activity Log

## 2026-11-12T17:37:46.157Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T17:48:32.005Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-12T19:43:45.817Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
