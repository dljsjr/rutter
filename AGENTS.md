# rutter Development Guidelines

This file holds lasting guidance only. Put the current state of the work in the journal, the tasks and the sprint documents, not here.

## What This Project Is

rutter is a CLI for structured exploration of coding-agent session JSONL history: Sandpiper and Pi first, then other harnesses such as Claude Code. It is intended to replace the old session-memory skill with a durable, DuckDB-backed tool.

Boundary: rutter queries raw transcript history; a memory store keeps selected typed facts. Do not make rutter mirror transcripts into the memory store.

## Documentation Map

| Topic                                                                  | Doc                                               |
| ---------------------------------------------------------------------- | ------------------------------------------------- |
| The design: decisions, content kinds, and the measurements behind them | `.sandpiper/docs/research/search-design.md`       |
| Sprint documents: goal, behaviour, module design, test drive, results  | `.sandpiper/docs/sprints/`                        |
| Product requirements and implementation boundaries                     | `docs/prd.md`                                     |
| Implementation status and verification                                 | `.sandpiper/docs/work-plan.md`                    |
| Prior art: Codex history-notes extension                               | `.sandpiper/docs/research/codex-history-notes.md` |

Read the design page before design or implementation work. Where the product requirements or `README.md` differ from it, the design page wins.

## Product Invariants

- JSONL session files are the source of truth. rutter never modifies them.
- rutter keeps no cache. DuckDB runs in memory over the session files on every query.
- Canned commands must cover the old session-memory skill's use cases before raw SQL sophistication counts as success.
- Knowledge of a harness's file format lives only in `src/harness/`. Commands query the shared tables.
- Agent-facing output should support TOON.
- The first validation slice is session-history exploration for memory recovery, not automatic memory-store ingestion.

## Workflow

Work in sprints. Do not plan beyond the current sprint, and do not create tickets for later sprints.

Keep documentation accurate as design and behavior change. Update it in the same change, not a later sprint.

1. Pick one complete vertical slice as the sprint goal.
2. Write a sprint document for that slice.
3. Create trail tickets for that sprint only.
4. Implement with red, green, refactor TDD, one behavior at a time.
5. Test drive the slice with the user at the end of the sprint.
6. Repeat until the MVP is complete.

When sub-agents implement a sprint:

- The lead writes the sprint document and the tickets, and keeps everything under `.sandpiper/`. Sub-agents never edit it.
- Give each task to a `rutter-dev` sub-agent (`.sandpiper/agents/rutter-dev.md`) in its own jj workspace (`isolation: "worktree"`). Run the first task alone, run tasks with separate files in parallel, and run the wiring task last.
- Commit before you spawn, and do not send the commit and the spawn in the same batch of tool calls. The workspace starts from the last commit that exists when the spawn runs.
- After a report, check `jj log` for divergent changes before you rebase the sub-agent's commits into one line. Abandon a divergent copy only when its tree equals the kept one.
- Read a sub-agent's files in its workspace, but do not run `jj` there.
- Before the test drive, put faults into the new code one at a time and confirm that the tests catch them. Add a test for each fault that survives.

## Rust Code

The product is the `rutter` crate.

Use real producer contracts to establish invariants. Check external inputs once at the boundary. Do not add downstream guards for impossible states fabricated by tests.

Check the crate with all three commands before every commit. Each must pass with no warnings.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

The tests need the `duckdb` command, version 2.0 or later, on `PATH`. Tests must never read the real session directory; they use `fixtures/` or data that the test builds.

Tests run inside a real agent session. A test that runs the binary removes or sets `AI_AGENT`, `PI_SESSION_ID`, `PI_SESSION_FILE` and `CLAUDE_CODE_SESSION_ID` itself, so that it does not take its harness or its active session from the caller. The suite must also pass with `AI_AGENT=claude-code_test_agent PI_SESSION_FILE=/nonexistent/file` in its environment.

## Packaging

The repository root is also a pi package (`package.json`, `extensions/rutter.ts`) and a Claude Code plugin and marketplace (`.claude-plugin/`, `hooks/hooks.json`). Both build this checkout with `scripts/setup.sh` and run it through `bin/rutter`. Both scripts are POSIX `sh`. The skill is `skills/rutter/SKILL.md`. [Sprint 8](.sandpiper/docs/sprints/sprint-08.md#package) records the design, and [sprint 9](.sandpiper/docs/sprints/sprint-09.md#install-and-develop) separates installing from a git remote from developing the checkout. To try the checkout in a session, run `sandpiper -e .` or `claude --plugin-dir .`.

Check a change to these files with:

```sh
sh tests/package_test.sh
shellcheck -s sh scripts/setup.sh bin/rutter tests/package_test.sh
shfmt -d scripts/setup.sh bin/rutter tests/package_test.sh
claude plugin validate .
```

`claude plugin validate .` warns that `version` is missing. Leave it out, so that Claude Code takes the commit as the version and installs follow new commits.

## Version Control

Use `jj` for version control.
