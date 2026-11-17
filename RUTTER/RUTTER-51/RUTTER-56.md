---
title: "Package rutter for pi and Claude Code"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-12T23:23:48.545Z
updated_at: 2026-11-13T02:14:08.398Z
---

# Package rutter for pi and Claude Code

Repository root as a pi package and a Claude Code plugin + marketplace. scripts/setup.sh builds target/release/rutter when stale; bin/rutter wrapper; package.json (skill, extension, postinstall); extensions/rutter.ts (bin on PATH, setup at session start); .claude-plugin/plugin.json and marketplace.json; hooks/hooks.json SessionStart asyncRewake. Builds the plugin's own copy, not cargo install --git (user decision). Spec: .sandpiper/docs/sprints/sprint-08.md#package.

---

# Activity Log

## 2026-11-12T23:23:48.658Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-12T23:28:24.825Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-13T02:14:08.399Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
