---
title: "Revise the skill from the sprint 14 field test"
status: COMPLETE
resolution: DONE
kind: TASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-20T05:15:29.573Z
updated_at: 2026-11-20T15:25:33.263Z
---

# Revise the skill from the sprint 14 field test

Field test 2026-11-19 (field-failures2 13m37s, field-stale2 11m29s). Both correct; stale query worked as written; --full replaced ~100 show calls. Skill fixes: open sweep for unmarked failures with --full to a file; custom_message notifications as failure evidence; count events not calls; parallel calls share entry_id in tools rows; place a call by the cd in its arguments; unnamed Claude Code copies of pi work (lower-case tool names), a copy can be the only record; sessions row fields. Ships as 0.4.1 on acceptance.

---

# Activity Log

## 2026-11-20T05:15:29.639Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-20T05:15:54.499Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-20T15:25:33.263Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
