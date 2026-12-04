# Contributing

## Set up

You need:

- Rust 1.100.0 with `rustfmt` and `clippy`. `rust-toolchain.toml` pins this version, and rustup installs it when you first run `cargo` in the repository. 1.100 is also the minimum version that `Cargo.toml` declares.
- [cargo-nextest](https://nexte.st), which runs the tests.

For the package checks, you also need `shellcheck`, `shfmt` and the `claude` command. If `bun` is installed, `tests/package_test.sh` also uses it to load the pi extension.

To check the dependencies, you need [cargo-deny](https://github.com/EmbarkStudios/cargo-deny). To check a change to a workflow, you need [zizmor](https://docs.zizmor.sh), [actionlint](https://github.com/rhysd/actionlint) and the GitHub CLI extension [gh-actions-lock](https://github.com/github/gh-actions-lock).

## Build

```sh
cargo build --release
./target/release/rutter --root fixtures/sessions search --keyword harbor
```

The second command searches the invented sessions in `fixtures/` and prints three hits.

## Run the checks

Run all three before every commit. Each must pass with no warnings:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
```

The tests never read a real session directory. They use `fixtures/` or files that they build in a temporary directory.

## Write tests

Work test first, one behavior at a time. Test through public functions or through the binary.

Library code returns typed errors from `src/error.rs`, made with `thiserror`: `UsageError` for mistakes on the command line, which exit with status 2, and `Error` for everything else, which exits with 1. Only `src/main.rs` uses `anyhow`. A test matches the variant and its fields, not the message; `tests/errors.rs` holds a snapshot of every message.

Check behavior through typed values, not through text that a command prints. A test of the binary checks the exit status, and reads what the command found from its `--format json` document with `common::json_document`. A usage error is exit status 2 with nothing on standard output: use `common::assert_usage_error`. Test argument parsing with `Cli::try_parse_from`, not through help text. Only snapshot tests compare text. The text renderers and the JSON and TOON documents of each command have [insta](https://insta.rs) snapshots in `tests/snapshots/`, so a change of layout or schema shows as a snapshot diff. Review a changed snapshot with `cargo insta review` from [cargo-insta](https://crates.io/crates/cargo-insta), and commit it with the change that caused it. The tests of `rutter skill` and `--version` compare with values that the test computes, not with snapshots, so that a release does not change them.

A test that runs the binary removes or sets `AI_AGENT`, `PI_SESSION_ID`, `PI_SESSION_FILE`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR`, `CLAUDE_CODE_SESSION_ID`, `CODEX_THREAD_ID`, `CODEX_SESSION_ID` and `CODEX_HOME` itself. Otherwise the binary takes its harness, its session store and its active session from the caller. The caller is the shell or the agent session that runs the tests. To make sure that no test depends on these variables, run the suite again with values that must not matter:

```sh
AI_AGENT=claude-code_test_agent PI_SESSION_FILE=/nonexistent/file \
  CODEX_THREAD_ID=00000000-0000-0000-0000-000000000000 cargo nextest run
```

Some tests remove the read permission from a file or a folder and check the error. If you run the tests as root, for example in a container, root can still read the file, so those tests skip their check.

## Change the fixtures

The fixtures are the invented sessions that the tests read. `fixtures/sessions/` holds pi sessions, `fixtures/claude-code/projects/` holds Claude Code sessions, `fixtures/tools/` holds pi and Claude Code sessions with tool calls and failed requests, and `fixtures/codex/` is a Codex home with Codex sessions. All their text is invented. Each set has a README with a table: of every searchable block in the first two, of every tool call and result in `fixtures/tools/`, and of every session file, searchable block and tool call in `fixtures/codex/`. `tests/extract.rs`, `tests/claude_code_tables.rs`, `tests/tool_blocks.rs`, `tests/codex_store.rs` and `tests/codex_tables.rs` compare those tables with what rutter extracts. If you change a fixture, update its table in the same change.

## Try a change in an agent session

The repository is a pi package and a Claude Code plugin. To load your checkout for one session, run one of these from the repository root:

```sh
pi -e .
claude --plugin-dir .
```

The two commands load the checkout in place and copy nothing. At the start of each session, `scripts/setup.sh` rebuilds `target/release/rutter` if a source file is newer than the binary. A pi package that you install from the path of your checkout behaves the same way in every session. Agents then run whatever the checkout holds.

Do not install the checkout through a Claude Code marketplace that you added from a local path. If you do, Claude Code copies the whole checkout, `target/` included, into its plugin cache.

## Check a change to the package

If you change `scripts/setup.sh`, `bin/rutter`, `package.json`, `extensions/rutter.ts`, `.claude-plugin/` or `hooks/hooks.json`, run:

```sh
sh tests/package_test.sh
shellcheck -s sh scripts/setup.sh bin/rutter tests/package_test.sh
shfmt -d scripts/setup.sh bin/rutter tests/package_test.sh
claude plugin validate .
```

`claude plugin validate .` warns that `version` is missing from the plugin manifest. The manifest leaves it out on purpose. Without it, Claude Code takes the commit as the version, and installations follow new commits.

## Check the dependencies

`deny.toml` holds the rules for the dependencies. If you add, remove or update a dependency, run:

```sh
cargo deny check
```

cargo-deny makes these checks:

| Check        | Rule                                                                                                           |
| ------------ | -------------------------------------------------------------------------------------------------------------- |
| `licenses`   | Each dependency uses a license that `deny.toml` allows. The list holds only licenses that the AGPL-3.0 accepts |
| `sources`    | Each dependency comes from crates.io. A git dependency or another registry fails the check                     |
| `bans`       | Two versions of one crate give a warning                                                                       |
| `advisories` | No dependency has a security advisory in the RustSec database                                                  |

If a new dependency uses a license that is not in the list, make sure that the AGPL-3.0 accepts the license before you add it to `deny.toml`.

## Update the documentation

If you change a command, an option or an output, update all of these in the same change:

- The [command reference](commands.md).
- The other pages in `docs/` that show the command, option or output.
- The agent skill in `skills/rutter/SKILL.md`.

[How rutter works](design.md) explains the design decisions and the measurements behind them. Read it before you change how rutter reads, selects or ranks text.

## Write the commit message

[git-cliff](https://git-cliff.org) makes `CHANGELOG.md` from the commit messages. Write the summary line as an imperative sentence, such as "Add project patterns and exclusions". The first word of the summary selects the section of the changelog:

| First word                                    | Section       |
| --------------------------------------------- | ------------- |
| `Add`, `Support`                              | Added         |
| `Rename`, `Change`, `Replace`, `Make`, `Move` | Changed       |
| `Remove`, `Drop`                              | Removed       |
| `Fix`                                         | Fixed         |
| `Document`, `Explain`, `Say`, `Describe`      | Documentation |

A summary that starts with "Revise the skill", or that names "the documentation", also goes into Documentation. All other summaries go into Changed. The changelog leaves out the commits whose summary starts with `Release`, `Close sprint` or `Plan sprint`. `cliff.toml` holds these rules. To see the sections of the commits since the last release, run `git cliff --unreleased --tag vX.Y.Z` with the next version.

## What CI checks

GitHub Actions runs three workflows from `.github/workflows/`:

| Workflow      | When it runs                                  | What it does                                                                                                                                                                                            |
| ------------- | --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ci.yml`      | For each push to `main` and each pull request | It checks the format, runs clippy and the tests, checks the licenses, bans and sources of the dependencies, and runs the package checks. If the change touches `.github/`, it also checks the workflows |
| `nightly.yml` | Each night, and when you start it by hand     | It builds and tests rutter on each release target, checks the security advisories of the dependencies, runs `cargo publish --dry-run`, and runs zizmor                                                  |
| `release.yml` | When you push a tag that starts with `v`      | It builds, tests and publishes a release. [Release rutter](releasing.md) describes it                                                                                                                   |

`ci.yml` runs on Linux, and its jobs run at the same time. It runs the tests twice. The second time, `AI_AGENT`, `PI_SESSION_FILE` and `CODEX_THREAD_ID` have the values that must not matter. It runs the package checks without `claude plugin validate .`, because that command needs Claude Code. A new push cancels the run of `ci.yml` that is in progress for the same branch or pull request.

`nightly.yml` runs on Linux and on macOS, for each target in [Release archives](releasing.md#release-archives). To start it by hand, run `gh workflow run nightly.yml`. It checks the security advisories each night, and not for each commit, because the advisory database changes independently of the code.

`ci.yml` and `nightly.yml` cache the Rust build. Only the runs on `main` save the cache. Pull requests only read it. `release.yml` uses no cache.

## Change a workflow

Before you commit a change to `.github/`, run these commands from the root of the repository. Each must report no problems:

```sh
zizmor --pedantic .github/workflows
actionlint
gh actions-lock
gh actions-lock --verify
```

- zizmor finds security problems, such as script injection, permissions that are too wide and credentials that stay on the runner.
- actionlint finds errors in the workflow syntax and in the expressions. If `shellcheck` is installed, actionlint also checks the scripts of the `run:` steps.
- `gh actions-lock` pins each action and the actions that it uses to a commit in `.github/workflows/actions.lock`. It can also change a `uses:` line to the exact version that it pinned. Review that change. For each commit that is new in the lockfile, read the upstream changes. Do not edit the lockfile by hand, and do not run `gh actions-lock --accept-moved`.
- `gh actions-lock --verify` makes sure that the lockfile is complete and current, and changes nothing.

If `gh actions-lock` reports that the owner or the repository of an action changed, stop. Another repository now uses that name. Tell the maintainer.

The `workflow-lint` job of `ci.yml` runs the same commands when a change touches `.github/`.

Every workflow follows these rules:

- Use only actions from `actions/*`, `github/*`, `rust-lang/*`, `actions-rust-lang/setup-rust-toolchain`, `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `taiki-e/install-action` and `zizmorcore/*`. Ask the maintainer before you add another source.
- Install a tool with `taiki-e/install-action` and `fallback: none`, or download a release binary and check its pinned SHA-256. Do not build a tool in CI.
- Start each workflow with `permissions: {}`. Give each job only the permissions that it needs, each with a comment that says why.
- Check out with `persist-credentials: false`. Do not use `pull_request_target`. Pass values from the event to a `run:` script only through `env:`.
- Use explicit runner labels, such as `ubuntu-24.04`, never `-latest`.
- Save caches only from `main`. `release.yml` uses no cache. Give `id-token: write` only to a job that attests files or publishes the crate.
- Keep the target matrices of `nightly.yml` and `release.yml` equal.
- Ask the maintainer before you add an ignore rule for zizmor.

### Test the Linux jobs with act

[act](https://github.com/nektos/act) runs the jobs of a workflow in Docker containers on your computer. Use it to test the logic of the Linux jobs before you push. You need Docker and act.

act needs an image for each runner label. To run one job of `ci.yml`, give its job ID:

```sh
act pull_request -W .github/workflows/ci.yml -j test \
  -P ubuntu-24.04=ghcr.io/catthehacker/ubuntu:act-24.04
```

The job IDs of `ci.yml` are `format`, `clippy`, `test`, `deny`, `package`, `changes` and `workflow-lint`. The act image does not hold the GitHub CLI, so `workflow-lint` fails in act. The commands in [Change a workflow](#change-a-workflow) make the same checks on your computer.

To run one Linux target of `nightly.yml`, select the job and the target:

```sh
GITHUB_TOKEN="$(gh auth token)" act workflow_dispatch -W .github/workflows/nightly.yml \
  -j test --matrix target:x86_64-unknown-linux-musl \
  -P ubuntu-24.04=ghcr.io/catthehacker/ubuntu:act-24.04 -s GITHUB_TOKEN
```

The other Linux jobs of `nightly.yml` are `advisories`, `publish-dry-run` and `zizmor`. `-s GITHUB_TOKEN` gives your token to the jobs that call GitHub, such as `zizmor`.

The `test` job builds the glibc targets on `ubuntu-22.04` and `ubuntu-22.04-arm`, and the musl targets on `ubuntu-24.04` and `ubuntu-24.04-arm`. Map each label to the act image of the same Ubuntu version, for example `-P ubuntu-22.04-arm=ghcr.io/catthehacker/ubuntu:act-22.04`. On a Mac with Apple silicon, add `--container-architecture linux/amd64` for the jobs that run on `ubuntu-22.04` or `ubuntu-24.04`. Do not add it for the `aarch64` targets.

act has these limits:

- It cannot get OIDC tokens. So it cannot attest files or publish on crates.io.
- It gets the actions itself from the `uses:` lines, not from `actions.lock`. A passing act run shows that the logic is correct, not that the locked actions are.
- Do not run the macOS jobs with act. act runs them directly on your computer, with no isolation, so their steps can change your system. Test the macOS jobs on GitHub with `gh workflow run nightly.yml`.

## License of contributions

You keep the copyright of your contribution. You license it under the same terms as the file that it changes: code, tests, fixtures, packaging and scripts under the [GNU Affero General Public License, version 3 only](../LICENSE), and the documentation and the agent skill under [CC BY 4.0](../LICENSE-DOCS). The README gives the full split.
