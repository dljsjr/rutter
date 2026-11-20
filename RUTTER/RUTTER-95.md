---
title: "Revise the skill from the sprint 13 field test"
status: COMPLETE
resolution: DONE
kind: TASK
priority: MEDIUM
assignee: AGENT
reporter: AGENT
created_at: 2026-11-20T02:23:38.080Z
updated_at: 2026-11-20T02:55:29.973Z
---

# Revise the skill from the sprint 13 field test

Field test 2026-11-19 (field-failures, field-stale). Both correct and thorough. Skill fixes: tools --errors --regex undercounts an error message (4 vs 18): count with search --kinds tool_result and read each hit; unmarked failures (pipes, background exit codes, fling_spawn/fling_close errors inside ok results); tools --regex matches call or output; tool_call text is name + space + JSON; parallel calls share one entry; what-happened-next show example; --until for one day; --limit 1 for totals; isError/toolCallId/toolName in pi line fields; rutter reads pi and Claude Code only. Ships as 0.3.1 on acceptance.

---

# Activity Log

## 2026-11-20T02:23:38.142Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-20T02:24:32.078Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-20T02:55:29.973Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: UNRESOLVED → DONE
