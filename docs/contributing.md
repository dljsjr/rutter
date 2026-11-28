# Contributing

This page shows you how to build rutter, run its checks, and try a change in an agent session.

## Set up

You need:

- A stable Rust toolchain with `rustfmt` and `clippy`. If you use rustup, `rust-toolchain.toml` selects it.
- [cargo-nextest](https://nexte.st), which runs the tests.

For the package checks, you also need `shellcheck`, `shfmt` and the `claude` command. If `bun` is installed, `tests/package_test.sh` also uses it to load the pi extension.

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

A test that runs the binary removes or sets `AI_AGENT`, `PI_SESSION_ID`, `PI_SESSION_FILE`, `PI_CODING_AGENT_DIR`, `PI_CODING_AGENT_SESSION_DIR` and `CLAUDE_CODE_SESSION_ID` itself. Otherwise the binary takes its harness, its session store and its active session from the caller. The caller is the shell or the agent session that runs the tests. To make sure that no test depends on these variables, run the suite again with values that must not matter:

```sh
AI_AGENT=claude-code_test_agent PI_SESSION_FILE=/nonexistent/file cargo nextest run
```

## Change the fixtures

The fixtures are the invented sessions that the tests read. `fixtures/sessions/` holds pi sessions, `fixtures/claude-code/projects/` holds Claude Code sessions, and `fixtures/tools/` holds pi and Claude Code sessions with tool calls and failed requests. All their text is invented. Each set has a README with a table: of every searchable block in the first two, and of every tool call and result in `fixtures/tools/`. `tests/extract.rs`, `tests/claude_code_tables.rs` and `tests/tool_blocks.rs` compare those tables with what rutter extracts. If you change a fixture, update its table in the same change.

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

## Update the documentation

If you change a command, an option or an output, update all of these in the same change:

- The [command reference](commands.md).
- The other pages in `docs/` that show the command, option or output.
- The agent skill in `skills/rutter/SKILL.md`.

[How rutter works](design.md) explains the design decisions and the measurements behind them. Read it before you change how rutter reads, selects or ranks text.

## License of contributions

You keep the copyright of your contribution. You license it under the same terms as the file that it changes: code, tests, fixtures, packaging and scripts under the [GNU Affero General Public License, version 3 only](../LICENSE), and the documentation and the agent skill under [CC BY 4.0](../LICENSE-DOCS). The README gives the full split.
