# rutter Development Guidelines

rutter is a Rust CLI that searches and reads the session JSONL files of coding agents: pi first, then other harnesses such as Claude Code. This file holds lasting rules only. Put the current state of the work in the sprint documents and the implementation status, not here.

## Documentation Map

| Topic                                                                  | Doc                                               |
| ---------------------------------------------------------------------- | ------------------------------------------------- |
| The design: decisions, content kinds, and the measurements behind them | `.sandpiper/docs/research/search-design.md`       |
| Product requirements and implementation boundaries                     | `.sandpiper/docs/prd.md`                          |
| Implementation status, sprint records and verification                 | `.sandpiper/docs/work-plan.md`                    |
| How to run a sprint, alone or with sub-agents                          | `.sandpiper/docs/sprint-workflow.md`              |
| The current sprint                                                     | `.sandpiper/docs/sprints/`                        |
| Accepted sprints                                                       | `.sandpiper/archive/sprints/`                     |
| Prior art: Codex history-notes extension                               | `.sandpiper/docs/research/codex-history-notes.md` |
| User docs: install, usage, command reference, contributing             | `README.md` and `docs/`                           |

Read the design page before design or implementation work. Where the product requirements, `README.md` or `docs/` differ from it, the design page wins.

## Product Invariants

- JSONL session files are the source of truth. rutter never modifies them.
- rutter keeps no cache. It reads the session files on every query, one file at a time per thread, and never holds the text of the whole history.
- rutter queries raw history. It does not write memory facts, and it does not mirror transcripts into a memory store.
- Canned commands must cover the common recall workflows (keyword search, context around a hit, where a session ended) before raw SQL sophistication counts as success.
- Knowledge of a harness's file format lives only in `src/harness/`. Commands read only the rows that `Harness::read` gives.
- Agent-facing output supports TOON.

## Workflow

Work in sprints, one complete vertical slice at a time, with red, green, refactor TDD. Do not plan beyond the current sprint. Before you plan or close a sprint, or give tasks to sub-agents, read `.sandpiper/docs/sprint-workflow.md`.

Keep documentation accurate as design and behavior change. Update it in the same change, not a later sprint.

## Rust Code

The product is the `rutter` crate.

Use real producer contracts to establish invariants. Check external inputs once at the boundary. Do not add downstream guards for impossible states fabricated by tests.

Check the crate with all three commands before every commit. Each must pass with no warnings.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

Tests must never read the real session directory. They use `fixtures/` or data that the test builds. `tests/extract.rs` and `tests/claude_code_tables.rs` read the block tables in `fixtures/README.md` and `fixtures/claude-code/README.md`, so keep those tables equal to the fixtures.

Tests run inside a real agent session. A test that runs the binary removes or sets `AI_AGENT`, `PI_SESSION_ID`, `PI_SESSION_FILE`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR` and `CLAUDE_CODE_SESSION_ID` itself, so that it does not take its harness, its session store or its active session from the caller. The suite must also pass with `AI_AGENT=claude-code_test_agent PI_SESSION_FILE=/nonexistent/file` in its environment.

## Packaging

The repository root is also a pi package (`package.json`, `extensions/rutter.ts`) and a Claude Code plugin and marketplace (`.claude-plugin/`, `hooks/hooks.json`). Both build the checkout with `scripts/setup.sh` and run it through `bin/rutter`. Both scripts are POSIX `sh`. The skill is `skills/rutter/SKILL.md`. To try the checkout in a session, run `pi -e .` or `claude --plugin-dir .`.

When you change any of these files, run the package checks in `docs/contributing.md`. `claude plugin validate .` warns that `version` is missing. Leave it out, so that Claude Code takes the commit as the version and installs follow new commits.

When you change a command, an option or an output, update `skills/rutter/SKILL.md`, `README.md` and `docs/` in the same change.

## Version Control

Use `jj` for version control. Run one `jj` command at a time, and pass commit messages on standard input, never through an interactive editor.
