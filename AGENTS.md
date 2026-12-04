# rutter

rutter is a Rust CLI that searches and reads the session JSONL files of coding agents: pi, Claude Code and Codex.

A maintainer's checkout can also hold `.sandpiper/`, which is not part of the repository: product requirements, the implementation status, the sprint workflow and the sprint records. When `.sandpiper/docs/work-plan.md` exists, read it before you plan or close work, and follow `.sandpiper/docs/sprint-workflow.md`.

## Invariants

- rutter never modifies session files. They are the source of truth.
- rutter keeps no cache. It reads the session files on every query, one file at a time per thread, and never holds the text of the whole history.
- rutter searches raw history. It does not write memory facts, and it does not copy transcripts into a memory store.
- Knowledge of a harness's file format lives only in the `harness` module (`src/harness.rs` and `src/harness/`). Commands read only the rows that `Harness::read` gives.
- rutter carries no code specific to an extension that is not public.
- Each command that reports results prints text, JSON and TOON from one report value, so the formats cannot disagree.

## Checks

Before every commit, run these. Each must pass with no warnings:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

The suite must also pass with values that must not matter in its environment:

```sh
AI_AGENT=claude-code_test_agent PI_SESSION_FILE=/nonexistent/file \
  CODEX_THREAD_ID=00000000-0000-0000-0000-000000000000 cargo nextest run
```

## Code and Tests

- Work in complete vertical slices with red, green, refactor TDD.
- Library code returns typed `thiserror` errors whose variants carry the facts as fields. Only `src/main.rs` uses `anyhow`. The error's type sets the exit status: 2 for errors of the command line, 1 for all others.
- Use real producer contracts to establish invariants. Check external inputs once at the boundary. Do not add downstream guards for impossible states fabricated by tests.
- Tests check behavior through typed values, never through rendered command output. "Write tests" in `docs/contributing.md` names the helpers.
- Only snapshot tests compare text. Read every new or changed snapshot before you accept it with `cargo insta review`.
- Tests never read the real session directory. They use `fixtures/` or data that the test builds.
- Tests run inside a real agent session, so a test that runs the binary removes or sets the harness variables itself. "Write tests" in `docs/contributing.md` lists them.

## When You Change

- Behavior or design: update the documentation that describes it in the same change. For a command, an option or an output, that is `docs/commands.md`, the other pages in `docs/` that show it, `README.md` and `skills/rutter/SKILL.md`.
- How rutter reads, selects or ranks text: read `docs/design.md` first.
- A fixture: update its table in the fixture's README in the same change. Five test files compare the tables with what rutter extracts.
- The pi package or the Claude Code plugin (`package.json`, `extensions/`, `.claude-plugin/`, `hooks/`, `scripts/`, `bin/`): run the package checks in `docs/contributing.md`. The scripts are POSIX `sh`. Leave `version` out of the plugin manifests, so that installs follow new commits. `claude plugin validate .` warns about it; the warning is expected.
- A dependency: run `cargo deny check`. Before you allow another license in `deny.toml`, make sure that the AGPL-3.0 accepts it.
- `.github/`: follow the rules and run the checks in "Change a workflow" in `docs/contributing.md`. Never edit `.github/workflows/actions.lock` by hand, and never run `gh actions-lock --accept-moved`. Ask the maintainer before you add an action from another source or an ignore rule for zizmor. If an `owner_id` or a `repo_id` changes, stop and tell the maintainer.

## Version Control

- When `jj root` succeeds, use jj, not git. Run one `jj` command at a time, and pass commit messages on standard input, never through an interactive editor.
- The first word of a commit summary selects its section in `CHANGELOG.md`. "Write the commit message" in `docs/contributing.md` lists the words. Never edit `CHANGELOG.md` by hand.

## This File

This file holds the rules that apply to most changes. When your change makes a line here wrong, fix the line in the same change. Propose a new rule in your report instead of adding it during other work.
