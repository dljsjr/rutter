# rutter Development Guidelines

rutter is a Rust CLI that searches and reads the session JSONL files of coding agents: pi first, then other harnesses such as Claude Code. This file holds lasting rules only.

## Documentation Map

| Topic                                                     | Doc                      |
| --------------------------------------------------------- | ------------------------ |
| What rutter is, installation, a first search              | `README.md`              |
| The design and the reasons behind it                      | `docs/design.md`         |
| Every command, option and output                          | `docs/commands.md`       |
| Session stores, harnesses, the active and nested sessions | `docs/harnesses.md`      |
| How to answer common questions with rutter                | `docs/search-history.md` |
| Building, testing, fixtures, the package checks and CI    | `docs/contributing.md`   |
| Releases, the release workflow and crates.io              | `docs/releasing.md`      |
| The agent skill                                           | `skills/rutter/SKILL.md` |

Read `docs/design.md` before design or implementation work.

A maintainer's checkout can also hold `.sandpiper/`, which is not part of the repository: product requirements, the implementation status, the sprint workflow and the sprint records. When `.sandpiper/docs/work-plan.md` exists, read it before you plan or close work, and follow `.sandpiper/docs/sprint-workflow.md`.

## Product Invariants

- JSONL session files are the source of truth. rutter never modifies them.
- rutter keeps no cache. It reads the session files on every query, one file at a time per thread, and never holds the text of the whole history.
- rutter queries raw history. It does not write memory facts, and it does not mirror transcripts into a memory store.
- Canned commands must cover the common recall workflows (keyword search, context around a hit, where a session ended) before raw SQL sophistication counts as success.
- Knowledge of a harness's file format lives only in `src/harness/`. Commands read only the rows that `Harness::read` gives.
- rutter carries no code specific to an extension that is not public.
- Agent-facing output supports TOON.

## Workflow

Work in complete vertical slices with red, green, refactor TDD.

Keep documentation accurate as design and behavior change. Update it in the same change, not later.

## Rust Code

The product is the `rutter` crate.

Library code returns typed errors made with `thiserror`, whose variants carry the facts as fields. Only `src/main.rs` uses `anyhow`. The exit status comes from the error's type: errors of the command line exit with 2, all others with 1.

Use real producer contracts to establish invariants. Check external inputs once at the boundary. Do not add downstream guards for impossible states fabricated by tests.

Check the crate with all three commands before every commit. Each must pass with no warnings.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

Tests check behavior through typed values, never through rendered command output. A test of the binary checks its exit status and whether its output is empty, and reads what a command found from its `--format json` document (`common::json_document`). A usage error is exit status 2 with an empty standard output (`common::assert_usage_error`). Argument parsing is tested with `Cli::try_parse_from`, never through help text. Only snapshot tests compare text: `insta` snapshots of the text renderers (`output`, `show_output`, `sessions_output`, `tools_output`), and one snapshot of the JSON and the TOON document of each command, which pin the shape that agents parse. Read every new or changed snapshot before you accept it with `cargo insta review`. `rutter skill` and `--version` compare with values that the test computes.

Tests must never read the real session directory. They use `fixtures/` or data that the test builds. `tests/extract.rs`, `tests/claude_code_tables.rs`, `tests/tool_blocks.rs`, `tests/codex_store.rs` and `tests/codex_tables.rs` read the tables in `fixtures/README.md`, `fixtures/claude-code/README.md`, `fixtures/tools/README.md` and `fixtures/codex/README.md`, so keep those tables equal to the fixtures.

Tests run inside a real agent session. A test that runs the binary removes or sets `AI_AGENT`, `PI_SESSION_ID`, `PI_SESSION_FILE`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR`, `CLAUDE_CODE_SESSION_ID`, `CODEX_THREAD_ID`, `CODEX_SESSION_ID` and `CODEX_HOME` itself, so that it does not take its harness, its session store or its active session from the caller. The suite must also pass with `AI_AGENT=claude-code_test_agent PI_SESSION_FILE=/nonexistent/file CODEX_THREAD_ID=00000000-0000-0000-0000-000000000000` in its environment.

## Packaging

The repository root is also a pi package (`package.json`, `extensions/rutter.ts`) and a Claude Code plugin and marketplace (`.claude-plugin/`, `hooks/hooks.json`). Both build the checkout with `scripts/setup.sh` and run it through `bin/rutter`. Both scripts are POSIX `sh`. The skill is `skills/rutter/SKILL.md`. To try the checkout in a session, run `pi -e .` or `claude --plugin-dir .`.

When you change any of these files, run the package checks in `docs/contributing.md`. `claude plugin validate .` warns that `version` is missing. Leave it out, so that Claude Code takes the commit as the version and installs follow new commits.

When you change a command, an option or an output, update `skills/rutter/SKILL.md`, `README.md` and `docs/` in the same change.

## Dependencies

When you add, remove or update a dependency, run `cargo deny check`. `deny.toml` allows only licenses that the AGPL-3.0 accepts and only crates.io as a source. Before you add a license to it, make sure that the AGPL-3.0 accepts the license.

## Workflows

`.github/workflows/` holds `ci.yml` (each push and pull request), `nightly.yml` (each night, every release target) and `release.yml` (version tags). When you change a workflow:

- Use only actions from `actions/*`, `github/*`, `rust-lang/*`, `actions-rust-lang/setup-rust-toolchain`, `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `taiki-e/install-action` and `zizmorcore/*`. Ask the maintainer before you add another source.
- Install a tool with `taiki-e/install-action` and `fallback: none`, or download a release binary and check its pinned SHA-256. Never build a tool in CI.
- Start each workflow with `permissions: {}`. Give each job only the permissions it needs, each with a comment that says why.
- Check out with `persist-credentials: false`. Do not use `pull_request_target`. Pass values from the event to a `run:` script only through `env:`.
- Use explicit runner labels, such as `ubuntu-24.04`, never `-latest`.
- Save caches only from `main`. `release.yml` uses no cache. Give `id-token: write` only to a job that attests files or publishes the crate.
- Keep the target matrices of `nightly.yml` and `release.yml` equal.

Before you commit, run these from the repository root. Each must report no problems:

```sh
zizmor --pedantic .github/workflows
actionlint
gh actions-lock
gh actions-lock --verify
```

`gh actions-lock` rewrites `.github/workflows/actions.lock` and can change `uses:` lines. Review the diff, and read the upstream changes for each new commit in the lockfile. Never edit the lockfile by hand, and never run `gh actions-lock --accept-moved`. If an `owner_id` or a `repo_id` changes, stop and tell the maintainer. Ask the maintainer before you add an ignore rule for zizmor.

## Version Control

The repository is a Git repository, colocated with jj in the maintainer's checkout. When `jj root` succeeds, use jj: run one `jj` command at a time, and pass commit messages on standard input, never through an interactive editor.

The first word of a commit summary selects its section in `CHANGELOG.md`. `docs/contributing.md` lists the words. Never edit `CHANGELOG.md` by hand. `docs/releasing.md` shows how to make it again.
