---
title: "Set up the Rust project, argument parsing and session fixtures"
status: COMPLETE
resolution: DONE
kind: SUBTASK
priority: MEDIUM
assignee: AGENT
reporter: USER
created_at: 2026-11-10T23:24:52.628Z
updated_at: 2026-11-11T15:33:28.325Z
---

# Set up the Rust project, argument parsing and session fixtures

Specification: `.sandpiper/docs/sprints/sprint-01.md`, sections Command line, Design, Fixtures and Checks.

## Work

- A `rutter` crate (edition 2024) with a library and a binary, `Cargo.lock` committed, `target/` ignored.
- `mise.toml` with `rust = "stable"`, and `rust-toolchain.toml` with the stable channel and the `clippy` and `rustfmt` components.
- Every crate the sprint document names, added now so that later tasks do not touch `Cargo.toml`.
- `src/lib.rs` declaring every module in the Design table. Modules owned by later tasks start as files with no items.
- `src/block.rs` with `Kind` and `TextBlock`.
- `src/cli.rs` and `src/main.rs`: argument parsing as specified. Until RUTTER-10, a valid `search` prints `search is not implemented yet` to stderr and exits with status 1.
- `fixtures/sessions/` and `fixtures/README.md` as specified.

## Acceptance

- Tests cover: `--help` lists `search`; a missing `--keyword`, a keyword with no terms and a limit below 1 each exit with status 2; `--dir` is accepted before and after `search`.
- Every fixture line except the cut-off last line parses as JSON, and `jj st` shows the fixtures as tracked.
- The three checks pass.

---

# Activity Log

## 2026-11-10T23:25:12.580Z

- **status**: NOT STARTED → IN PROGRESS
- **assignee**: UNASSIGNED → AGENT

## 2026-11-10T23:40:36.206Z

- **status**: IN PROGRESS → NEEDS REVIEW

## 2026-11-11T15:33:28.327Z

- **status**: NEEDS REVIEW → COMPLETE
- **resolution**: DONE
