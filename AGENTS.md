# rutter Development Guidelines

## What This Project Is

rutter is a CLI for structured exploration of Sandpiper session JSONL history. It is intended to replace the old session-memory skill with a durable, DuckDB-backed tool.

Boundary: rutter queries raw transcript history; a memory store keeps selected typed facts. Do not make rutter mirror transcripts into the memory store.

## Documentation Map

| Topic | Doc |
|---|---|
| Product scope, non-goals, architecture, CLI shape | `docs/prd.md` |
| Implementation phases and acceptance gates | `.sandpiper/docs/work-plan.md` |
| Search design direction, newer than the PRD: query-time filters, no cache, measurements | `.sandpiper/docs/research/search-design.md` |
| Prior art: Codex history-notes extension | `.sandpiper/docs/research/codex-history-notes.md` |
| Sprint documents: goal, behaviour, module design, test drive, results | `.sandpiper/docs/sprints/` (sprint 1 is `sprint-01.md`) |

## Product Invariants

- JSONL session files are the source of truth.
- DuckDB cache state is derived and rebuildable.
- Canned commands must cover the old session-memory skill's use cases before raw SQL sophistication counts as success.
- Agent-facing output should support TOON.
- The first validation slice is session-history exploration for memory recovery, not automatic memory-store ingestion.

## Workflow

Work in sprints. Do not plan beyond the current sprint, and do not create tickets for later sprints.

1. Pick one complete vertical slice as the sprint goal.
2. Write a sprint document for that slice.
3. Create trail tickets for that sprint only.
4. Implement with red, green, refactor TDD, one behavior at a time.
5. Test drive the slice with the user at the end of the sprint.
6. Repeat until the MVP is complete.

This replaces the phase plan in `.sandpiper/docs/work-plan.md`.

## Repo State

Sprint 1 built the first slice of the CLI as the `rutter` crate: `rutter search --keyword` over user and assistant text. It is done and accepted. `docs/prd.md`, `.sandpiper/docs/work-plan.md`, `README.md` and the DuckDB cache invariant above predate the design direction in `.sandpiper/docs/research/search-design.md` and have not been rewritten. Read that page before design or implementation work. It is the current statement of the design and marks what is settled.

Check Rust code with all three commands before every commit. Each must pass with no warnings. The tests need the `duckdb` command, version 2.0 or later, on `PATH`.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

Sprint tasks are implemented by sub-agents that use the `rutter-dev` definition in `.sandpiper/agents/`.

Use `jj` for version control.
