---
title: "Remove the rule for a private provider's Claude Code copies"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-24T16:06:49.818Z
updated_at: 2026-11-28T20:40:55.416Z
---

# Remove the rule for a private provider's Claude Code copies

Doug (2026-11-24): rutter must not carry code specific to an extension he owns that is not public. Remove pi::linked_claude_code_sessions and its use in Harness::active_caller: under claude-code, the active set no longer reads PI_SESSION_FILE for the entries of a private provider extension. Update tests, docs/harnesses.md, the Claude Code skill reference and search-design decision 30.

---

# Activity Log

## 2026-11-24T16:06:49.888Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-24T16:09:19.559Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-28T20:40:55.416Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
