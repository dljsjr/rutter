---
title: "Revise the skill for session inspection, not only recall"
status: COMPLETE
resolution: DONE
kind: TASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-19T22:27:38.454Z
updated_at: 2026-11-19T23:00:15.626Z
---

# Revise the skill for session inspection, not only recall

User request 2026-11-19: the skill overfits on recall. In a sandpiper-ai session an agent that had loaded the skill and used rutter 26 times still wrote Python over $PI_SESSION_FILE to list hidden system notifications in its own session. Causes: description framed rutter as memory only and said 'Not for the current conversation'; nothing showed how to inspect the active session or injected custom_message entries; rutter shows text only, so stop reasons, usage, details and non-message entries need a script.

Done: description covers inspection incl. the current session; intro splits Recall and Inspection; new 'Inspect a session' workflow (--session $PI_SESSION_ID / $CLAUDE_CODE_SESSION_ID, nested sub-agent id, custom_message regex, show neighbors, what rutter does not show, pi line fields for scripts); Limits routes there; README and docs/search-history.md updated; sprint-workflow gains 'Release a change between sprints' (patch version).

Field test 2026-11-19 (Fable 5.2, skill offered by description, not forced): field-inspect read the skill on its own and followed Inspect a session: rutter search found the 9 notifications, show gave neighbors, then scripts on the file for usage/stopReason; found the 50% repeats come from a failed response (ENOTFOUND, 536% usage) plus a restart. 11m34s. field-recall correct in 1m30s (cwd-on-hits decision, in Doug's words). Revisions from notes: pi line fields, show skips text-less entries without a mark, notes-first stop only when notes agree. Checks: 643 tests pass in both environments, fmt, clippy, prettier, skill validation, package_test, claude plugin validate.

On acceptance: Cargo 0.2.1, work-plan record, close, cargo install.

---

# Activity Log

## 2026-11-19T22:27:38.517Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-19T22:43:14.121Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-19T22:43:23.306Z

- **description**: 1 line → updated (7 lines)

## 2026-11-19T23:00:15.626Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
