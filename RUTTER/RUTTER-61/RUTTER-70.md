---
title: "Separate the install and develop paths for the package"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-17T16:42:54.839Z
updated_at: 2026-11-19T03:14:42.297Z
---

# Separate the install and develop paths for the package

User decision 2026-11-17: support two modes. Install: from a git remote (pi git:, Claude Code marketplace), clean clone, build on install/update, a rutter already on PATH comes first. Develop: load the checkout per session (sandpiper -e, claude --plugin-dir), rebuild when sources change, nothing copied. Pi extension appends bin/; skill line for an older rutter; README Install and Develop sections; replace the Claude Code local-marketplace install with --plugin-dir. Remote still needed for the install path.

---

# Activity Log

## 2026-11-17T16:42:54.895Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-17T16:45:38.827Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-19T03:14:42.297Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
