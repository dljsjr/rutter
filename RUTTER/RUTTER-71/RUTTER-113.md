---
title: "Untrack .sandpiper and the research tooling"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-25T14:53:11.752Z
updated_at: 2026-11-28T20:40:55.416Z
---

# Untrack .sandpiper and the research tooling

Doug (2026-11-24/25): untrack all of .sandpiper (docs, archive, agent definitions); public-facing content moves to docs/ (the design rationale into docs/design.md). The research tooling goes too (scripts other than setup.sh, schemas/, 7 shell tests): tests/classifier_prompt_test.sh reads an agent definition. Keep the files locally. AGENTS.md routes to docs/ with a conditional line for local maintainer docs. Backing up the untracked docs is out of scope for now.

---

# Activity Log

## 2026-11-25T14:53:35.254Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-25T14:58:03.850Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-28T20:40:55.416Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
